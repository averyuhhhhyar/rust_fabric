//! Hook declarations travel in a separate, read-only binary record. Nothing
//! here opens a JAR, loads Java, or depends on the host linker.
use data_encoding::HEXLOWER;
use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use syn::{Error, FnArg, ItemFn, LitStr, Pat, ReturnType, Type, parse::Parser, spanned::Spanned};

mod panama;

#[derive(Copy, Clone)]
struct Value {
    desc: &'static str,
    variant: &'static str,
    get: &'static str,
    writable: bool,
    // String and JString have identical descriptors. Only String crosses
    // the Unicode conversion boundary.
    raw_string: bool,
}

fn ty_name(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        Type::Reference(r) => ty_name(&r.elem),
        Type::Tuple(t) if t.elems.is_empty() => Some("()".into()),
        _ => None,
    }
}

fn value(ty: &Type) -> syn::Result<Value> {
    let name = ty_name(ty);
    let (desc, variant, get) = match name.as_deref() {
        Some("i32") => ("I", "Int", "i"),
        Some("i64") => ("J", "Long", "j"),
        Some("i8") => ("B", "Byte", "b"),
        Some("i16") => ("S", "Short", "s"),
        Some("u16") => ("C", "Char", "c"),
        Some("bool") => ("Z", "Bool", "z"),
        Some("f32") => ("F", "Float", "f"),
        Some("f64") => ("D", "Double", "d"),
        Some("String" | "str" | "JString") => ("Ljava/lang/String;", "Object", "l"),
        Some("JObject") => ("Ljava/lang/Object;", "Object", "l"),
        Some("()") => ("V", "Void", "v"),
        _ => {
            return Err(Error::new_spanned(
                ty,
                "expected a JVM primitive, String, JString, JObject or ()",
            ));
        }
    };
    Ok(Value {
        desc,
        variant,
        get,
        writable: false,
        raw_string: name.as_deref() == Some("JString"),
    })
}

impl Value {
    fn slice(ty: &Type, writable: bool) -> syn::Result<Self> {
        if ty_name(ty).as_deref() == Some("u8") {
            return Ok(Self {
                desc: "[B",
                variant: "UnsignedByte",
                get: "b",
                writable,
                raw_string: false,
            });
        }
        let mut element = value(ty)?;
        element.writable = writable;
        element.desc = match element.desc {
            "I" => "[I",
            "J" => "[J",
            "B" => "[B",
            "S" => "[S",
            "C" => "[C",
            "F" => "[F",
            "D" => "[D",
            _ => {
                return Err(Error::new_spanned(ty, "Panama expects a numeric slice"));
            }
        };
        Ok(element)
    }

    fn abi(self) -> TokenStream {
        match self.desc.trim_start_matches('[') {
            "B" if self.variant == "UnsignedByte" => quote!(u8),
            "B" => quote!(i8),
            "S" => quote!(i16),
            "C" => quote!(u16),
            "I" => quote!(i32),
            "J" => quote!(i64),
            "Z" => quote!(bool),
            "F" => quote!(f32),
            "D" => quote!(f64),
            "V" => quote!(()),
            "Ljava/lang/String;" => quote!(jni::objects::JString<'local>),
            _ => quote!(jni::objects::JObject<'local>),
        }
    }
}

fn options(action: &str, args: TokenStream) -> syn::Result<BTreeMap<String, String>> {
    let mut opts = BTreeMap::new();
    syn::meta::parser(|key| {
        let name = key
            .path
            .get_ident()
            .ok_or_else(|| key.error("expected a hook option"))?
            .to_string();
        if action == "event" {
            if !matches!(
                name.as_str(),
                "class"
                    | "name"
                    | "behavior"
                    | "exceptions"
                    | "factory"
                    | "phases"
                    | "phase"
                    | "abi"
            ) {
                return Err(key.error("unknown custom event option"));
            }
        } else if !matches!(
            name.as_str(),
            "class"
                | "abi"
                | "segments"
                | "name"
                | "method"
                | "kind"
                | "side"
                | "at"
                | "target"
                | "ordinal"
                | "index"
                | "require"
                | "priority"
                | "descriptor"
                | "slice_from"
                | "slice_to"
                | "shift"
                | "remap"
                | "capture"
                | "locals"
        ) {
            return Err(key.error("unknown Java integration option"));
        }
        let value = key.value()?.parse::<LitStr>()?.value();
        if value.trim().is_empty() || opts.insert(name, value).is_some() {
            return Err(key.error("empty or duplicate hook option"));
        }
        Ok(())
    })
    .parse2(args)?;
    Ok(opts)
}

pub fn expand(action: &str, args: TokenStream, mut item: ItemFn) -> syn::Result<TokenStream> {
    let mut opts = options(action, args)?;
    let name = item.sig.ident.clone();
    let fail = |message: &str| Error::new(name.span(), message);
    let reflection = action == "reflect";
    let panama = match opts.get("abi").map(String::as_str) {
        None | Some("jni") => false,
        Some("panama") if matches!(action, "export" | "event") => true,
        _ => return Err(fail("abi must be jni, or panama for a Java export")),
    };
    if item.sig.asyncness.is_some()
        || !matches!(item.sig.safety, syn::Safety::Default)
        || item.sig.abi.is_some()
        || item.sig.variadic.is_some()
        || item
            .sig
            .generics
            .params
            .iter()
            .any(|p| !matches!(p, syn::GenericParam::Lifetime(_)))
    {
        return Err(fail(
            "expected a synchronous Rust function with a concrete signature",
        ));
    }
    if !opts.contains_key("class") {
        return Err(fail("missing class = \"package.Class\""));
    }
    if action == "mixin" && !opts.contains_key("method") {
        return Err(fail("missing method = \"name(descriptor)return\""));
    }
    opts.entry("name".into())
        .or_insert_with(|| name.to_string());
    let mut context = None;
    let mut params = Vec::new();
    for (i, arg) in item.sig.inputs.iter().enumerate() {
        let FnArg::Typed(arg) = arg else {
            return Err(fail("expected a free function"));
        };
        let Pat::Ident(pat) = arg.pat.as_ref() else {
            return Err(fail("use plain parameter names"));
        };
        if i == 0 && ty_name(&arg.ty).as_deref() == Some("Java") {
            context = Some(pat.ident.clone());
            continue;
        }
        let ty = if panama
            && let Type::Reference(reference) = arg.ty.as_ref()
            && let Type::Slice(slice) = reference.elem.as_ref()
        {
            if reference.lifetime.is_some() {
                return Err(Error::new(
                    arg.span(),
                    "Panama slices live only for one call. Omit the explicit lifetime",
                ));
            }
            Value::slice(&slice.elem, reference.mutability.is_some())?
        } else {
            value(&arg.ty)?
        };
        if ty.desc == "V"
            || (matches!(*arg.ty, Type::Reference(_)) && !reflection && !ty.desc.starts_with('['))
        {
            return Err(Error::new(
                arg.span(),
                "expected a value argument in a native callback",
            ));
        }
        params.push((pat.ident.clone(), ty, matches!(*arg.ty, Type::Reference(_))));
    }
    let mut fallible = false;
    let result = match &item.sig.output {
        ReturnType::Default => value(&syn::parse_quote!(()))?,
        ReturnType::Type(_, ty) => {
            if let Type::Path(p) = ty.as_ref()
                && let Some(last) = p.path.segments.last()
                && last.ident == "Result"
                && let syn::PathArguments::AngleBracketed(generic) = &last.arguments
                && let Some(syn::GenericArgument::Type(inner)) = generic.args.first()
            {
                fallible = true;
                value(inner)?
            } else {
                value(ty)?
            }
        }
    };
    let parameters = params.iter().map(|(_, ty, _)| ty.desc).collect::<String>();
    let descriptor = format!("({parameters}){}", result.desc);
    // An event must have one abstract method left after excluding public
    // Object methods (JLS 9.8). A static export also cannot hide inherited
    // instance methods, including protected clone() and finalize().
    if matches!(action, "event" | "export") {
        let method = opts["name"].as_str();
        let collision = match (method, parameters.as_str()) {
            ("notify" | "notifyAll" | "getClass" | "toString" | "hashCode", "")
            | ("equals", "Ljava/lang/Object;")
            | ("wait", "" | "J" | "JI") => true,
            ("clone" | "finalize", "") => action == "export",
            _ => false,
        };
        if collision {
            return Err(fail(&format!(
                "method {method}({parameters}) conflicts with java.lang.Object, choose another Java name"
            )));
        }
    }
    if panama && (context.is_some() || fallible || descriptor.contains('L')) {
        return Err(fail(
            "Panama exports accept primitives and numeric slices and return a primitive or ()",
        ));
    }
    if action == "event" {
        if opts["name"] == "fire" || opts["name"] == "createEvent" {
            return Err(fail(
                "custom events reserve the method names fire and createEvent",
            ));
        }
        if result.desc != "V" && !opts.contains_key("behavior") {
            return Err(fail(
                "a non-void custom event requires an explicit behavior",
            ));
        }
        if panama && descriptor.contains('[') {
            return Err(fail("a Panama event only accepts primitive arguments"));
        }
    }
    let segments = opts.contains_key("segments");
    if segments && (!panama || !descriptor.contains('[')) {
        return Err(fail(
            "segments requires a Panama export with at least one numeric slice",
        ));
    }
    let writable = params
        .iter()
        .enumerate()
        .filter(|(_, (_, ty, _))| ty.writable)
        .map(|(i, _)| i.to_string())
        .collect::<Vec<_>>();
    if !writable.is_empty() {
        opts.insert("writes".into(), writable.join(","));
    }
    let package =
        std::env::var("CARGO_PKG_NAME").map_err(|_| fail("missing Cargo package name"))?;
    let record = serde_json::json!({"action":action,"options":opts,"signature":descriptor,"package":package,"function":name.to_string()});
    let json = serde_json::to_vec(&record).map_err(|e| fail(&e.to_string()))?;
    let hash = HEXLOWER.encode(&Sha256::digest(&json)[..12]);
    // Older packagers cannot safely copy writes back or validate direct borrows.
    let mut data = if segments || !writable.is_empty() {
        b"RFH2"
    } else {
        b"RFH1"
    }
    .to_vec();
    data.extend((json.len() as u32).to_le_bytes());
    data.extend(json);
    let length = data.len();
    let data = Literal::byte_string(&data);
    let export = format!("rustfabric_hook_{hash}");
    let metadata = quote! {
        // SAFETY: fixed, relocation-free data. The name is a digest of the declaration.
        #[used]
        #[cfg_attr(target_os="macos",unsafe(link_section="__DATA,__rfhooks"))]
        #[cfg_attr(not(target_os="macos"),unsafe(link_section=".rfhooks"))]
        #[unsafe(export_name=#export)]
        pub static DECLARATION:[u8;#length]=*#data;
    };
    if reflection {
        if !fallible || context.is_none() || !item.block.stmts.is_empty() {
            return Err(fail("use fn method(java: &mut Java, ...) -> Result<T> {}"));
        }
        let ctx = context.unwrap();
        let mut setup = Vec::new();
        let mut values = Vec::new();
        for (i, (arg, ty, borrowed)) in params.iter().enumerate() {
            let variant = format_ident!("{}", ty.variant);
            let value = match ty.desc {
                "Ljava/lang/String;" if !ty.raw_string => {
                    let local = format_ident!("__rf_str_{i}");
                    setup.push(
                        quote!(let #local=jni::objects::Auto::new(#ctx.env.new_string(#arg)?);),
                    );
                    quote!(&#local)
                }
                "Ljava/lang/Object;" | "Ljava/lang/String;" if !borrowed => quote!(&#arg),
                _ => quote!(#arg),
            };
            values.push(quote!(jni::JValue::#variant(#value)));
        }
        let getter = format_ident!("{}", result.get);
        let bridge_method = format!("rf{hash}");
        let marker = format!("__rustfabric_use_v2[reflect.{hash}]__");
        let ret = if result.raw_string {
            quote!(#ctx.env.cast_local::<jni::objects::JString>(returned.l()?))
        } else if result.desc == "Ljava/lang/String;" {
            quote! {
                let string=jni::objects::Auto::new(#ctx.env.cast_local::<jni::objects::JString>(returned.l()?)?);
                string.try_to_string(#ctx.env)
            }
        } else {
            quote!(returned.#getter())
        };
        *item.block = syn::parse_quote!({
            use ::fabric::__private::jni;
            if !const { ::fabric::__private::retains_reflection(#hash) }{
                return ::fabric::__private::omitted(#marker);
            }
            #(#setup)*
            let returned=#ctx.env.call_static_method(#ctx.bridge,jni::jni_str!(jni=::fabric::__private::jni,#bridge_method),jni::jni_sig!(jni=::fabric::__private::jni,#descriptor),&[#(#values),*])?;
            #ret
        });
        return Ok(quote! {#item const _:()={#metadata};});
    }
    if panama {
        let native = panama::expand(&hash, &name, params.iter().map(|p| p.1), result, segments);
        return Ok(quote! {
            #item
            const _: () = {
                #metadata
                #native
            };
        });
    }
    let symbol = format!("Java_org_rustfabric_generated_H{hash}_invoke");
    let mut args = Vec::new();
    let mut call = Vec::new();
    let mut string_inputs = Vec::new();
    if context.is_some() {
        call.push(quote!(&mut ::fabric::java::Java {
            env: __env,
            bridge: &__bridge
        }));
    }
    for (i, (_, ty, _)) in params.iter().enumerate() {
        let arg = format_ident!("a{i}");
        let abi = ty.abi();
        args.push(quote!(#arg:#abi));
        if ty.desc == "Ljava/lang/String;" && !ty.raw_string {
            // Convert before the optional Java context exclusively borrows the environment.
            string_inputs.push(quote!(let #arg = #arg.try_to_string(__env)?;));
        }
        call.push(quote!(#arg));
    }
    let ret = result.abi();
    let propagate = fallible.then(|| quote!(?));
    let finish = if result.desc == "Ljava/lang/String;" && !result.raw_string {
        quote!(__env.new_string(__value))
    } else {
        quote!(Ok(__value))
    };
    Ok(quote! {
        #item
        const _:()={
            use ::fabric::__private::jni;
            #metadata
            // SAFETY: the packager emits only the matching static JNI method
            // and verifies the class and descriptor before including it.
            #[unsafe(export_name=#symbol)]
            pub extern "system" fn invoke<'local>(
                mut __raw:jni::EnvUnowned<'local>,
                _class:jni::objects::JClass<'local>,
                __bridge:jni::objects::JClass<'local>,
                #(#args),*
            )->#ret{
                __raw.with_env(|__env| -> jni::errors::Result<#ret>{
                    #(#string_inputs)*
                    let __value=#name(#(#call),*)#propagate;
                    #finish
                }).resolve::<jni::errors::ThrowRuntimeExAndDefault>()
            }
        };
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_methods_cannot_shadow_object_but_can_overload_it() {
        let hook = |action, name: &str, item| {
            expand(action, quote!(class = "test.Example", name = #name), item)
        };
        let empty: ItemFn = syn::parse_quote!(
            fn callback() {}
        );
        for action in ["event", "export"] {
            for name in [
                "wait",
                "notify",
                "notifyAll",
                "getClass",
                "hashCode",
                "toString",
            ] {
                let err = hook(action, name, empty.clone()).unwrap_err();
                assert!(err.to_string().contains("java.lang.Object"));
            }
            for (name, item) in [
                (
                    "wait",
                    syn::parse_quote!(
                        fn callback(ms: i64) {}
                    ),
                ),
                (
                    "wait",
                    syn::parse_quote!(
                        fn callback(ms: i64, ns: i32) {}
                    ),
                ),
                (
                    "equals",
                    syn::parse_quote!(
                        fn callback(other: JObject) {}
                    ),
                ),
            ] {
                let err = hook(action, name, item).unwrap_err();
                assert!(err.to_string().contains("java.lang.Object"));
            }
            for name in ["wait", "notify", "equals"] {
                assert!(
                    hook(
                        action,
                        name,
                        syn::parse_quote!(
                            fn callback(id: i32) {}
                        )
                    )
                    .is_ok()
                );
            }
        }
        for method in ["clone", "finalize"] {
            assert!(hook("export", method, empty.clone()).is_err());
        }
        assert!(
            expand(
                "event",
                quote!(class = "test.Example"),
                syn::parse_quote!(
                    fn notify() {}
                )
            )
            .is_err()
        );
        assert!(
            hook(
                "event",
                "onFailure",
                syn::parse_quote!(
                    fn notify() {}
                )
            )
            .is_ok()
        );
    }

    #[test]
    fn event_declarations_are_isolated_from_other_hook_options() {
        let item: ItemFn = syn::parse_quote!(
            fn permit(height: i32) -> bool {
                height < 5
            }
        );
        let options = quote!(class = "test.Example", behavior = "stop_on_false");
        assert!(expand("export", options.clone(), item.clone()).is_err());
        assert!(
            expand(
                "event",
                quote!(class = "test.Example", at = "HEAD"),
                item.clone()
            )
            .is_err()
        );
        assert!(expand("event", quote!(class = "test.Example"), item.clone()).is_err());
        assert!(expand("event", quote!(#options, name="fire"), item.clone()).is_err());
        assert!(expand("event", options, item).is_ok());
    }
    #[test]
    fn java_strings_share_descriptors_but_keep_their_ownership_model() {
        let owned = value(&syn::parse_quote!(String)).unwrap();
        let local = value(&syn::parse_quote!(fabric::java::JString<'local>)).unwrap();
        assert_eq!(local.desc, owned.desc);
        assert!(local.raw_string && !owned.raw_string);
        assert!(
            expand(
                "export",
                quote!(class = "example.Text", abi = "panama"),
                syn::parse_quote!(
                    fn leak(text: JString) -> JString {
                        text
                    }
                )
            )
            .is_err()
        );
    }

    #[test]
    fn direct_buffers_require_numeric_slices_and_an_elided_lifetime() {
        let options = quote!(class = "example.Test", abi = "panama", segments = "direct");
        for item in [
            syn::parse_quote!(
                fn escape(_: &'static [i32]) {}
            ),
            syn::parse_quote!(
                fn escape(x: &'static [i32]) {}
            ),
            syn::parse_quote!(
                fn escape(x: &'static mut [i32]) {}
            ),
            syn::parse_quote!(
                fn invalid(x: &[bool]) {}
            ),
            syn::parse_quote!(
                fn scalar(x: i32) {}
            ),
        ] {
            assert!(expand("export", options.clone(), item).is_err());
        }
        assert!(
            expand(
                "export",
                quote!(class = "example.Test", segments = "x"),
                syn::parse_quote!(
                    fn invalid(x: i32) {}
                )
            )
            .is_err()
        );
    }
}
