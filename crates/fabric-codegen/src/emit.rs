use crate::usage::{Plan, class_for, marker, method_name, screen};
use crate::{
    Projection, Report,
    parse::{Member, primitive},
};
use anyhow::{Context, Result, ensure};
use heck::{ToSnakeCase, ToUpperCamelCase};
use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};
use std::collections::BTreeMap;

/// The checked-in facade type-checks unreachable Rust branches. At package
/// time, only the selected JNI declarations and their implementations are emitted.
pub fn bindings(
    projection: &Projection,
    report: &Report,
    plan: &Plan,
    facade: bool,
) -> Result<String> {
    let mut omitted = vec![];
    let mut opaque = vec![];
    let mut declarations = Vec::new();
    let mut objects = Vec::new();
    let mut views = Vec::new();
    for (class, members) in &report.generated {
        let spec = &projection.classes[class];
        let java = &spec.java;
        let ty = format_ident!("{class}");
        let type_key = format!("type.{class}");
        if !facade && !plan.has_type(class) {
            continue;
        }
        if spec.by_value {
            let (value, convert, raw) = enumeration(plan, &ty, java, &report.values[class]);
            if facade {
                omitted.push(value);
            } else {
                views.push(convert);
                declarations.push(raw);
            }
            continue;
        }
        if screen(class) {
            if facade {
                let label = marker(&format!("screen.{class}"));
                omitted.push(quote! {
                    pub enum #ty {}
                    impl projected::Screen for #ty {}
                    impl EventScreen for #ty {
                        const NAME:&'static str=stringify!(#ty);
                    }
                    #[cfg(all(rf_facade,not(rf_live=#type_key)))]
                    impl ScreenType for #ty {
                        fn matches(_: &Screen<'_,'_>)->Result<bool> { omitted(#label) }
                    }
                });
            } else {
                views.push(quote! {
                    impl ScreenType for #ty {
                        fn matches(screen:&Screen<'_,'_>)->Result<bool>{screen.test::<raw::#ty>()}
                    }
                });
                declarations.push(quote!{jni::bind_java_type!{pub #ty => #java, type_map={},fields{},methods{},}});
            }
            continue;
        }
        if facade {
            opaque.push(quote!(#[cfg(not(rf_live=#type_key))] opaque!(#ty);));
            objects.push(ty.clone());
        }
        let mut stubs = vec![];
        let mut type_map = BTreeMap::<Ident, String>::new();
        let mut fields = vec![];
        let mut methods = vec![];
        let mut wrappers = vec![];
        for m in members {
            let name = &m.name;
            let rust = method_name(spec, m, members);
            let key = format!("method.{class}.{rust}");
            if !facade && !plan.includes(&key) {
                continue;
            }
            let used_types = &mut type_map;
            let func: Ident =
                syn::parse_str(&rust).with_context(|| format!("invalid Rust name {rust}"))?;

            let mut args = vec![];
            let mut public_args = vec![];
            let mut arg_names = vec![];
            let mut prepare = vec![];
            for (i, p) in m.parameters.iter().enumerate() {
                let arg = format_ident!("arg{i}");
                if matches!(p.as_str(), "String" | "java.lang.String") {
                    args.push(quote!(#arg: JString));
                    public_args.push(quote!(#arg: &str));
                    prepare.push(quote!(let #arg = Auto::new(env.new_string(#arg)?);));
                    arg_names.push(quote!(&*#arg));
                } else if let Some(target) = class_for(projection, p) {
                    let obj = format_ident!("{target}");
                    if target != class {
                        used_types.insert(obj.clone(), projection.classes[target].java.clone());
                    }
                    args.push(quote!(#arg:#obj));
                    if projection.classes[target].by_value {
                        public_args.push(quote!(#arg: #obj));
                        prepare.push(quote!(let #arg=Auto::new(#arg.java(&mut env)?);));
                        arg_names.push(quote!(&*#arg));
                    } else {
                        public_args.push(quote!(#arg: &#obj<'frame,'local>));
                        prepare.push(quote!(let #arg=#arg.local()?.1;));
                        arg_names.push(quote!(#arg));
                    }
                } else {
                    let (_, raw, public) = crate::parse::named_primitive(p)
                        .with_context(|| format!("unsupported parameter {p} in {class}.{name}"))?;
                    let raw = format_ident!("{raw}");
                    let public = format_ident!("{public}");
                    args.push(quote!(#arg: #raw));
                    public_args.push(quote!(#arg: #public));
                    arg_names.push(quote!(#arg));
                }
            }
            let desc = m
                .descriptor
                .rsplit(')')
                .next()
                .context("missing descriptor")?;
            // java.util.List returns Object. Use the verified SAM element
            // type for the Rust result, dependency graph and worker routing.
            let element = crate::lists::result_descriptor(m)?;
            let desc = element.as_deref().unwrap_or(desc);
            let is_reference = desc.starts_with(['L', '[']);
            ensure!(
                m.write || desc != "V",
                "void method {class}.{name} must be marked under writes"
            );
            ensure!(
                !m.write || m.is_method,
                "field {class}.{name} cannot be called as a mutator"
            );
            let Mapping {
                raw,
                mut public,
                mut convert,
            } = mapping(projection, m, desc, used_types, class)
                .with_context(|| format!("binding {class}.{name}"))?;
            if desc == "V" {
                convert = quote! {raw.#func(&env, #(#arg_names),*)};
            } else if m.nullable {
                ensure!(is_reference, "invalid nullable primitive in {class}.{name}");
                public = quote!(Option<#public>);
                convert = quote! {
                    if value.is_null() { return Ok(None); }
                    Ok(Some(#convert))
                };
            } else {
                convert = quote!(Ok(#convert));
            }
            if facade {
                let label = marker(&key);
                let unused = (0..m.parameters.len()).map(|i| format_ident!("arg{i}"));
                stubs.push(quote! {
                    #[cfg(not(rf_live=#key))]
                    #[inline]
                    pub fn #func(&self, #(#public_args),*) -> Result<#public> {
                        let _=(#(#unused,)*);
                        omitted(#label)
                    }
                });
                continue;
            }
            let check = (is_reference && !m.nullable).then(|| quote!(non_null = true,));
            let factory = spec
                .extensions
                .iter()
                .find(|e| e.is_static && e.member == m.name);
            let factory_call = if let Some(extension) = factory {
                let owner = format_ident!("{}Factory{}", class, name.to_upper_camel_case());
                let owner_class = &extension.java;
                let defs = type_map.iter().map(|(name, path)| quote!(#name=>#path));
                declarations.push(quote! {
                    jni::bind_java_type! {
                        pub #owner => #owner_class,
                        type_map={#ty=>#java,#(#defs,)*},
                        methods{ static fn #func { name=#name, sig=(value:#ty)->#raw, non_null=true, } },
                    }
                });
                Some(quote!(let value=raw::#owner::#func(&mut env,raw)?;))
            } else {
                if spec.callback_only {
                    // The jni crate supplies the actual erased List methods.
                    if desc == "V" {
                        convert = quote!(list.clear(&env));
                    }
                } else if m.is_method {
                    methods.push(
                        quote!(fn #func { name = #name, sig = (#(#args),*) -> #raw, #check }),
                    );
                } else {
                    fields.push(quote!(#func { name = #name, sig = #raw, get = #func, #check }));
                }
                None
            };
            let doc = format!(
                "Java {}.{} {}",
                m.owner.replace('/', "."),
                name,
                m.descriptor
            );

            let borrow = if is_reference
                || m.parameters.iter().any(|p| {
                    p == "String"
                        || p == "java.lang.String"
                        || class_for(projection, p)
                            .is_some_and(|name| projection.classes[name].by_value)
                }) {
                quote!(let mut env = frame.env_mut()?;)
            } else {
                quote!(let env = frame.env()?;)
            };
            let receiver = if is_reference {
                quote!(&mut env)
            } else {
                quote!(&env)
            };
            let remote = routed_call(projection, m, desc, &ty, &func)?;
            let read = if let Some(call) = factory_call {
                Some(call)
            } else if spec.callback_only {
                Some(crate::lists::invoke(m))
            } else {
                (desc != "V").then(|| quote!(let value = raw.#func(#receiver, #(#arg_names),*)?;))
            };
            wrappers.push(quote! {
                #[doc = #doc]
                #[inline]
                pub fn #func(&self, #(#public_args),*) -> Result<#public> {
                    #[cfg(feature = "parallel")]
                    if let Backing::Shared(reader) = &self.inner {
                        #remote
                    }
                    let (frame, raw) = self.local()?;
                    #borrow
                    #(#prepare)*
                    #read
                    #convert
                }
            });
        }
        if facade {
            omitted.push(quote! {
                #[doc=#java]
                pub type #ty<'frame,'local>=View<'frame,'local,raw::#ty<'local>>;
                #[cfg(rf_facade)]
                impl<'frame,'local> #ty<'frame,'local>{#(#stubs)*}
            });
        } else {
            let defs = type_map.iter().map(|(name, path)| quote!(#name=>#path));
            declarations.push(quote! {
                jni::bind_java_type! {
                    pub #ty => #java,
                    type_map={#(#defs,)*},
                    fields{#(#fields,)*},
                    methods{#(#methods,)*},
                }
            });
            views.push(quote! {impl<'frame,'local> #ty<'frame,'local>{#(#wrappers)*}});
        }
    }
    let api = u64::from_str_radix(&plan.selection.api, 16)?;
    if facade {
        let file = syn::parse2(quote! {
            const SIGNATURES_API:u64=#api;
            #[cfg(rf_facade)]
            mod signatures { #(#opaque)* }
            #(#omitted)*
            #[doc(hidden)]
            pub enum Stored<'frame,'local>{
                Empty,
                Consumed,
                Text(std::sync::Arc<str>),
                ObjectResult(Auto<'local, jni::objects::JObjectArray<'local>>),
                PositionResult(Auto<'local, jni::objects::JDoubleArray<'local>>),
                #(#objects(#objects<'frame,'local>),)*
            }
        })?;
        return Ok(format!(
            "// Generated Rust signatures for the complete validated API.\n{}",
            prettyplease::unparse(&file)
        ));
    }
    // Decode captured Java references alongside the original event roots.
    // Mask words are consumed by the dispatcher before Arguments::decode.
    let mut wire = plan.events.clone();
    let mut masks = vec![];
    let mut registrations = vec![];
    for event in &mut wire {
        let id = event.id;
        if let Some(groups) = plan.filters.get(&id) {
            event.args.extend(super::filters::captures(groups));
            let super::usage::Layout { objects, scalars } = super::usage::Layout::arguments(event);
            masks.push(quote!(#id=>Some((#objects,#scalars))));
            for group in groups {
                let key = &group.key;
                registrations.push(quote!((#id,#key)));
            }
        }
    }
    let mask = if masks.is_empty() {
        quote!(
            pub const fn event_mask(_: i32) -> Option<(usize, usize)> {
                None
            }
        )
    } else {
        quote!(pub const fn event_mask(id:i32)->Option<(usize,usize)>{
            match id {#(#masks,)* _=>None}
        })
    };
    let words = plan.publication_words();
    let mut lanes = plan
        .admission()
        .map(|(event, base)| quote!(#event => Some(#base),))
        .peekable();
    let admission = if lanes.peek().is_none() {
        quote!(
            pub const fn admission_words(_: i32) -> Option<usize> {
                None
            }
        )
    } else {
        quote!(pub const fn admission_words(event:i32)->Option<usize> {
            match event {#(#lanes)* _=>None}
        })
    };
    let roots = super::events::roots(&wire, &plan.filters)?;
    let event_ids: Vec<_> = plan.events.iter().map(|e| e.id).collect();
    let full = plan.full();
    let export = super::events::export(plan);
    let selected = syn::parse2(quote! {
        #export
        const _:()=assert!(SIGNATURES_API==#api,"Cargo Fabric and the mod use different binding catalogs");
        pub mod raw {
            #[cfg(rf_facade)]
            #[allow(unused_imports)]
            pub use super::signatures::*;
            #(#declarations)*
        }
        pub const FULL:bool=#full;
        pub const ENABLED:&[i32]=&[#(#event_ids),*];
        pub const FILTERS:&[(i32,&str)]=&[#(#registrations),*];
        pub const PUBLICATION_WORDS: usize = #words;
        #admission
        #mask
        #(#views)*
        #roots
    })?;
    Ok(format!(
        "// Generated by cargo fabric generate. See versions/26.4.1.json.\n{}",
        prettyplease::unparse(&selected)
    ))
}

struct Mapping {
    raw: TokenStream,
    public: TokenStream,
    convert: TokenStream,
}

/// JVM descriptors select the ABI. Source types supply erased generic arguments.
fn mapping(
    projection: &Projection,
    member: &Member,
    desc: &str,
    type_map: &mut BTreeMap<Ident, String>,
    owner: &str,
) -> Result<Mapping> {
    if let Some((_, raw, public)) = primitive(desc) {
        let raw = format_ident!("{raw}");
        let public = format_ident!("{public}");
        return Ok(Mapping {
            raw: quote!(#raw),
            public: quote!(#public),
            convert: quote!(value),
        });
    }
    if let Some((_, raw, public)) = desc.strip_prefix('[').and_then(primitive) {
        let raw = format_ident!("{raw}");
        let public = format_ident!("{public}");
        return Ok(Mapping {
            raw: quote!([#raw]),
            public: quote!(Vec<#public>),
            convert: quote!({
                let array = Auto::new(value);
                let mut values = vec![#public::default(); array.len(&env)?];
                array.get_region(&env, 0, &mut values)?;
                values
            }),
        });
    }
    match desc {
        "V" => Ok(Mapping {
            raw: quote!(void),
            public: quote!(()),
            convert: TokenStream::new(),
        }),
        "Ljava/lang/String;" => Ok(Mapping {
            raw: quote!(JString),
            public: quote!(String),
            convert: quote!({
                let string = Auto::new(value);
                string.try_to_string(&env)?
            }),
        }),
        "[Ljava/lang/String;" => Ok(Mapping {
            raw: quote!([JString]),
            public: quote!(Vec<String>),
            convert: quote!({
                let array = Auto::new(value);
                let size = array.len(&env)?;
                let mut items = Vec::with_capacity(size);
                for i in 0..size {
                    let item = Auto::new(array.get_element(&mut env, i)?);
                    items.push(item.try_to_string(&env)?);
                }
                items
            }),
        }),
        "Ljava/util/List;" => {
            let element = member
                .java_type
                .split_once('<')
                .and_then(|(_, rest)| rest.strip_suffix('>'))
                .context("expected a concrete List element type")?;
            let (name, _) = projection
                .classes
                .iter()
                .find(|(_, spec)| {
                    spec.java == element || spec.java.rsplit('.').next() == Some(element)
                })
                .with_context(|| format!("unbound List element {element}"))?;
            let ty = format_ident!("{name}");
            Ok(Mapping {
                raw: quote!(JList),
                public: quote!(Vec<#ty<'frame,'local>>),
                convert: quote!({
                    let list = Auto::new(value);
                    let size = list.size(&env)?;
                    let mut values = Vec::with_capacity(size as usize);
                    for i in 0..size {
                        let item = list.get(&mut env, i)?;
                        if item.is_null() { return Err(jni::errors::Error::NullPtr("List element")); }
                        values.push(View::new(frame, env.cast_local::<raw::#ty>(item)?));
                    }
                    values
                }),
            })
        }
        _ => {
            let (name, target) = projection
                .classes
                .iter()
                .find(|(_, c)| !c.callback_only && c.matches_descriptor(desc))
                .with_context(|| format!("unbound return type {desc}"))?;
            let ty = format_ident!("{name}");
            if owner != name {
                type_map.insert(ty.clone(), target.java.clone());
            }
            if target.by_value {
                return Ok(Mapping {
                    raw: quote!(#ty),
                    public: quote!(#ty),
                    convert: quote!({ let value=Auto::new(value); #ty::from_ordinal(value.ordinal(&env)?) }),
                });
            }
            Ok(Mapping {
                raw: quote!(#ty),
                public: quote!(#ty<'frame, 'local>),
                convert: quote!(View::new(frame, value)),
            })
        }
    }
}

/// Generate the worker half of a call. The calling thread receives plain
/// values or table indices. Java references never enter a channel.
fn routed_call(
    projection: &Projection,
    member: &Member,
    desc: &str,
    owner: &Ident,
    func: &Ident,
) -> Result<TokenStream> {
    let mut prepare = vec![];
    let mut keys = vec![];
    let mut resolve = vec![];
    let mut args = vec![];
    for (i, p) in member.parameters.iter().enumerate() {
        let arg = format_ident!("arg{i}");
        match p.as_str() {
            "String" | "java.lang.String" => {
                prepare.push(quote!(let #arg = #arg.to_owned();));
                keys.push(quote!(threaded::Argument::Text(#arg.clone())));
                args.push(quote!(&#arg));
            }
            "double" => {
                keys.push(quote!(threaded::Argument::Number(#arg.to_bits())));
                args.push(quote!(#arg));
            }
            "float" => {
                keys.push(quote!(threaded::Argument::Number(u64::from(#arg.to_bits()))));
                args.push(quote!(#arg));
            }
            obj if class_for(projection, obj)
                .is_some_and(|name| projection.classes[name].by_value) =>
            {
                keys.push(quote!(threaded::Argument::Number(#arg.ordinal() as u64)));
                args.push(quote!(#arg));
            }
            obj if class_for(projection, obj).is_some() => {
                let ty = format_ident!("{}", class_for(projection, obj).unwrap());
                prepare.push(quote!(let #arg=#arg.slot(*reader)?;));
                keys.push(quote!(threaded::Argument::Number(#arg as u64)));
                resolve.push(quote!(
                    let Stored::#ty(#arg)=&objects[#arg] else { return Err(jni::errors::Error::WrongObjectType) };
                ));
                args.push(quote!(#arg));
            }
            _ => {
                keys.push(quote!(threaded::Argument::Number(#arg as u64)));
                args.push(quote!(#arg));
            }
        }
    }
    let (store, restore) = if desc == "Ljava/util/List;" {
        let element = member
            .java_type
            .split_once('<')
            .and_then(|(_, rest)| rest.strip_suffix('>'))
            .context("unbound List type")?;
        let (name, _) = projection
            .classes
            .iter()
            .find(|(_, c)| c.java == element || c.java.rsplit('.').next() == Some(element))
            .context("unbound List element type")?;
        let ty = format_ident!("{name}");
        (
            quote! {
                let first = objects.len();
                objects.extend(value.into_iter().map(Stored::#ty));
                Ok(first..objects.len())
            },
            quote!(.map(|ids| ids.map(|id| View::remote(reader.child(id))).collect())),
        )
    } else if let Some((name, _)) = projection
        .classes
        .iter()
        .find(|(_, c)| !c.by_value && !c.callback_only && c.matches_descriptor(desc))
    {
        let ty = format_ident!("{name}");
        let save = quote!({
            let slot = objects.len();
            objects.push(Stored::#ty(value));
            slot
        });
        if member.nullable {
            (
                quote!(Ok(value.map(|value| #save))),
                quote!(.map(|id| id.map(|i| View::remote(reader.child(i))))),
            )
        } else {
            (
                quote!(Ok(#save)),
                quote!(.map(|id| View::remote(reader.child(id)))),
            )
        }
    } else {
        (quote!(Ok(value)), TokenStream::new())
    };
    // A return value says nothing about purity. A mutator must run every
    // time, even if consecutive arguments and results happen to be equal.
    let (route, cache_key) = if member.write {
        (quote!(write), TokenStream::new())
    } else {
        let method = format!("{owner}.{func}");
        (quote!(read), quote!(#method, vec![#(#keys),*],))
    };
    let call = quote!(source.#func(#(#args),*));
    let invoke = if desc == "V" {
        call
    } else {
        quote! {
            let value = #call?;
            #store
        }
    };
    Ok(quote! {
        #(#prepare)*
        return reader.#route(#cache_key move |objects, id| {
            let Stored::#owner(source) = &objects[id] else {
                return Err(jni::errors::Error::WrongObjectType);
            };
            #(#resolve)*
            #invoke
        }) #restore;
    })
}

/// Event arguments cross by ordinal. Emit actual JNI code only when a
/// selected getter returns an enum or a method accepts one as an argument.
fn enumeration(
    plan: &Plan,
    ty: &Ident,
    java: &str,
    names: &[String],
) -> (TokenStream, TokenStream, TokenStream) {
    let ids = (0..names.len() as i32).collect::<Vec<_>>();
    let variants = names
        .iter()
        .map(|name| format_ident!("{}", name.to_upper_camel_case()))
        .collect::<Vec<_>>();
    let fields = names
        .iter()
        .map(|name| format_ident!("get_{}", name.to_snake_case()))
        .collect::<Vec<_>>();
    let to_java = plan.includes(&format!("to_java.{ty}"));
    let from_java = plan.includes(&format!("from_java.{ty}"));
    let convert = to_java.then(|| {
        quote! {
            impl #ty {fn java<'local>(self,env:&mut Env<'local>)->Result<raw::#ty<'local>> {
                match self {
                    #(Self::#variants=>raw::#ty::#fields(env),)*
                    Self::Unknown(_)=>Err(jni::errors::Error::WrongObjectType),
                }
            }}
        }
    });
    let value = quote! {
        #[derive(Debug,Clone,Copy,PartialEq,Eq,Hash)]
        pub enum #ty {
            #(#variants,)*
            Unknown(i32),
        }
        impl #ty {
            pub const fn from_ordinal(index:i32)->Self {
                match index { #(#ids=>Self::#variants,)* other=>Self::Unknown(other) }
            }
            pub const fn ordinal(self)->i32 {
                match self { #(Self::#variants=>#ids,)* Self::Unknown(index)=>index }
            }
            pub const fn java_name(self)->Option<&'static str> {
                match self { #(Self::#variants=>Some(#names),)* Self::Unknown(_)=>None }
            }
        }
    };
    let mut raw = TokenStream::new();
    if to_java || from_java {
        let getters = to_java
            .then(|| quote! {#(static #fields {name=#names,sig=#ty,get=#fields,non_null=true,},)*});
        let ordinal = from_java.then(|| quote! {fn ordinal {name="ordinal",sig=()->jint,},});
        raw = quote! {jni::bind_java_type!{pub #ty=>#java,type_map={},fields{#getters},methods{#ordinal},}};
    }
    (value, convert.unwrap_or_default(), raw)
}
