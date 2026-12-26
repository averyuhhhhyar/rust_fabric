//! Hook declarations travel in a separate, read-only binary record. Nothing
//! here opens a JAR, loads Java, or depends on the host linker.
use data_encoding::HEXLOWER;
use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use syn::{Error, FnArg, ItemFn, LitStr, Pat, ReturnType, Type, parse::Parser, spanned::Spanned};

#[derive(Copy, Clone)]
struct Value {
    desc: &'static str,
    variant: &'static str,
    get: &'static str,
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
    let (desc, variant, get) = match ty_name(ty).as_deref() {
        Some("i32") => ("I", "Int", "i"),
        Some("i64") => ("J", "Long", "j"),
        Some("i8") => ("B", "Byte", "b"),
        Some("i16") => ("S", "Short", "s"),
        Some("u16") => ("C", "Char", "c"),
        Some("bool") => ("Z", "Bool", "z"),
        Some("f32") => ("F", "Float", "f"),
        Some("f64") => ("D", "Double", "d"),
        Some("String") | Some("str") => ("Ljava/lang/String;", "Object", "l"),
        Some("JObject") => ("Ljava/lang/Object;", "Object", "l"),
        Some("()") => ("V", "Void", "v"),
        _ => {
            return Err(Error::new_spanned(
                ty,
                "expected a JVM primitive, String, JObject or ()",
            ));
        }
    };
    Ok(Value { desc, variant, get })
}

impl Value {
    fn slice(mut self, ty: &Type) -> syn::Result<Self> {
        self.desc = match self.desc {
            "I" => "[I",
            "J" => "[J",
            "B" => "[B",
            "S" => "[S",
            "C" => "[C",
            "F" => "[F",
            "D" => "[D",
            _ => {
                return Err(Error::new_spanned(
                    ty,
                    "Panama expects an immutable numeric slice",
                ));
            }
        };
        Ok(self)
    }

    fn abi(self) -> TokenStream {
        match self.desc.trim_start_matches('[') {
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

fn options(args: TokenStream) -> syn::Result<BTreeMap<String, String>> {
    let mut opts = BTreeMap::new();
    syn::meta::parser(|key| {
        let name = key
            .path
            .get_ident()
            .ok_or_else(|| key.error("expected a hook option"))?
            .to_string();
        if !matches!(
            name.as_str(),
            "class"
                | "abi"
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
    let mut opts = options(args)?;
    let name = item.sig.ident.clone();
    let fail = |message: &str| Error::new(name.span(), message);
    let reflection = action == "reflect";
    let panama = match opts.get("abi").map(String::as_str) {
        None | Some("jni") => false,
        Some("panama") if action == "export" => true,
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
            && reference.mutability.is_none()
            && let Type::Slice(slice) = reference.elem.as_ref()
        {
            value(&slice.elem)?.slice(&arg.ty)?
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
    let descriptor = format!(
        "({}){}",
        params.iter().map(|(_, ty, _)| ty.desc).collect::<String>(),
        result.desc
    );
    if panama && (context.is_some() || fallible || descriptor.contains('L')) {
        return Err(fail(
            "Panama exports accept primitives and numeric slices and return a primitive or ()",
        ));
    }
    let package =
        std::env::var("CARGO_PKG_NAME").map_err(|_| fail("missing Cargo package name"))?;
    let record = serde_json::json!({"action":action,"options":opts,"signature":descriptor,"package":package,"function":name.to_string()});
    let json = serde_json::to_vec(&record).map_err(|e| fail(&e.to_string()))?;
    let hash = HEXLOWER.encode(&Sha256::digest(&json)[..12]);
    let mut data = b"RFH1".to_vec();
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
                "Ljava/lang/String;" => {
                    let local = format_ident!("__rf_str_{i}");
                    setup.push(
                        quote!(let #local=jni::objects::Auto::new(#ctx.env.new_string(#arg)?);),
                    );
                    quote!(&#local)
                }
                "Ljava/lang/Object;" if !borrowed => quote!(&#arg),
                _ => quote!(#arg),
            };
            values.push(quote!(jni::JValue::#variant(#value)));
        }
        let getter = format_ident!("{}", result.get);
        let bridge_method = format!("rf{hash}");
        let marker = format!("__rustfabric_use_v2[reflect.{hash}]__");
        let ret = if result.desc == "Ljava/lang/String;" {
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
    let symbol = format!("Java_org_rustfabric_generated_H{hash}_invoke");
    let mut args = Vec::new();
    let mut call = Vec::new();
    let mut slices = Vec::new();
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
        if ty.desc.starts_with('[') {
            let len = format_ident!("n{i}");
            args.push(quote!(#arg: *const #abi, #len: i32));
            slices.push(quote! {
                if #len < 0 || (#len > 0 && (#arg.is_null() || !#arg.is_aligned())) {
                    return -2;
                }
                let #arg = if #len == 0 {
                    &[][..]
                } else {
                    // SAFETY: the private FFM adapter copies a numeric array
                    // into its own arena, which stays live through this call.
                    unsafe { ::std::slice::from_raw_parts(#arg, #len as usize) }
                };
            });
            call.push(quote!(#arg));
            continue;
        }
        args.push(quote!(#arg:#abi));
        if ty.desc == "Ljava/lang/String;" {
            // Convert before the optional Java context exclusively borrows the environment.
            string_inputs.push(quote!(let #arg = #arg.try_to_string(__env)?;));
        }
        call.push(quote!(#arg));
    }
    let ret = result.abi();
    if panama {
        let symbol = format!("rustfabric_panama_{hash}");
        let (out, write) = if result.desc == "V" {
            (quote!(), quote!())
        } else {
            (
                quote!(__out: *mut #ret,),
                quote! {
                    if __out.is_null() { return -2; }
                    // SAFETY: the adapter allocated an aligned result slot
                    // of the declared primitive type for this invocation.
                    unsafe { __out.write(__value); }
                },
            )
        };
        return Ok(quote! {
            #item
            const _: () = {
                #metadata
                // SAFETY: the name is derived from the full declaration.
                // The matching Panama adapter uses the same C ABI and types.
                #[unsafe(export_name = #symbol)]
                pub unsafe extern "C" fn invoke(#out #(#args),*) -> i32 {
                    #(#slices)*
                    match ::std::panic::catch_unwind(|| #name(#(#call),*)) {
                        Ok(__value) => {
                            #write
                            0
                        }
                        Err(payload) => {
                            // A panic payload may itself panic on drop.
                            ::std::mem::forget(payload);
                            -1
                        }
                    }
                }
            };
        });
    }
    let propagate = fallible.then(|| quote!(?));
    let finish = if result.desc == "Ljava/lang/String;" {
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
