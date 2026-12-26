//! Generate strongly typed listener signatures from the actual Fabric SAMs.
use crate::{
    Argument, Behavior, Event,
    usage::{Layout, Plan, marker},
};
use anyhow::Result;
use heck::ToUpperCamelCase;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::{BTreeMap, BTreeSet};

pub fn roots(events: &[Event]) -> Result<TokenStream> {
    let mut cases = vec![];
    let mut roots = BTreeSet::new();
    for e in events {
        let mut decode = vec![];
        for (index, arg) in e.args.iter().filter(|arg| !arg.scalar()).enumerate() {
            let ty = format_ident!("{}", arg.ty);
            let read = if arg.ty == "String" {
                quote!({
                    let env = frame.env.borrow();
                    let string = Auto::new(env.cast_local::<jni::objects::JString>(value)?);
                    Stored::Text(string.try_to_string(&env)?.into())
                })
            } else {
                roots.insert(ty.clone());
                quote!({
                    let raw=frame.env.borrow_mut().cast_local::<raw::#ty>(value)?;
                    Stored::#ty(View::new(frame,raw))
                })
            };
            let value = if arg.nullable {
                quote!(if value.is_null(){Stored::Empty}else{#read})
            } else {
                let name = format!("{}.{} argument {}", e.family(), e.name, index);
                quote!({if value.is_null() {return Err(jni::errors::Error::NullPtr(#name));} #read})
            };
            decode.push(quote! {
                let value=inputs.next().unwrap();
                slots[#index]=#value;
            });
        }
        let id = e.id;
        let client = e.client;
        let policy = format_ident!("{}", format!("{:?}", e.behavior));
        cases.push(quote!(#id=>{#(#decode)* (#client,Policy::#policy)}));
    }
    let decode = if cases.is_empty() {
        quote! {let _=(frame,id,inputs,scalars);std::hint::black_box(Err(jni::errors::Error::WrongObjectType))}
    } else {
        let setup = if events.iter().any(|e| e.args.iter().any(|a| !a.scalar())) {
            quote! {let mut inputs=inputs.into_iter();let mut slots=std::array::from_fn(|_|Stored::Empty);}
        } else {
            quote! {let _=(frame,inputs);let slots=std::array::from_fn(|_|Stored::Empty);}
        };
        quote! {
            #setup
            let (client,policy)=match id {#(#cases,)* _=>return Err(jni::errors::Error::WrongObjectType)};
            Ok((Self{slots,scalars},client,policy))
        }
    };
    let projected = roots.iter().map(|ty| {
        quote!(
            Self::#ty(_)=>threaded::Root::Object(|proxy|Stored::#ty(View::remote(proxy))),
        )
    });
    Ok(quote! {
        impl<'frame,'local> Arguments<'frame,'local> {
            pub fn decode(frame:Frame<'frame,'local>,id:i32,inputs:[JObject<'local>;6],scalars:[i64;4])->Result<(Self,bool,Policy)>{
                #decode
            }
        }
        #[cfg(feature="parallel")]
        impl Stored<'_,'_> {
            fn project(&self)->threaded::Root {
                match self {
                    Self::Empty=>threaded::Root::Empty,
                    Self::Text(s)=>threaded::Root::Text(std::sync::Arc::clone(s)),
                    #(#projected)*
                    _=>unreachable!("only event arguments can be projected"),
                }
            }
        }
    })
}

fn parameter(arg: &Argument, slot: usize, field: usize) -> TokenStream {
    let name = format_ident!("arg{field}");
    let ty = format_ident!("{}", arg.ty);
    if arg.by_value {
        let value = quote!(fabric_bindings::#ty::from_ordinal(args.scalars[#slot] as i32));
        return if arg.nullable {
            quote!(#name:[Option<fabric_bindings::#ty>] => (args.scalars[#slot]>=0).then(||#value))
        } else {
            quote!(#name:[fabric_bindings::#ty] => #value)
        };
    }
    let value = match arg.ty.as_str() {
        "i32" => quote!(args.scalars[#slot] as i32),
        "i64" => quote!(args.scalars[#slot]),
        "bool" => quote!(args.scalars[#slot]!=0),
        "f32" => quote!(f32::from_bits(args.scalars[#slot] as u32)),
        "f64" => quote!(f64::from_bits(args.scalars[#slot] as u64)),
        "String" => return quote!(#name: [&str] => text_arg!(args,#slot)),
        _ if arg.nullable => {
            return quote!(#name: [Option<&fabric_bindings::#ty<'frame,'local>>] => optional_arg!(args,#slot,#ty));
        }
        _ => {
            return quote!(#name: [&fabric_bindings::#ty<'frame,'local>] => object_arg!(args,#slot,#ty));
        }
    };
    quote!(#name: [#ty] => #value)
}

pub fn api(events: &[Event]) -> Result<String> {
    let mut sides = vec![];
    for client in [true, false] {
        let (side, kind, bounds, stop) = if client {
            (
                quote!(client),
                quote!(client),
                quote!([]),
                quote!(ClientLifecycleEvents::CLIENT_STOPPING),
            )
        } else {
            (
                quote!(server),
                quote!(shared),
                quote!([Send, Sync]),
                quote!(ServerLifecycleEvents::SERVER_STOPPED),
            )
        };
        let mut families: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let mut kinds = BTreeMap::new();
        let mut defs = vec![];
        for event in events.iter().filter(|e| e.client == client) {
            let family = format_ident!("{}", event.family());
            let name = format_ident!("{}", event.name);
            let id = event.id;
            let label = marker(&event.key());
            let shape: Vec<_> = event
                .args
                .iter()
                .map(|arg| (&arg.ty, arg.nullable))
                .collect();
            let key = format!("{shape:?}:{:?}", event.behavior);
            let ty = kinds.entry(key).or_insert_with(|| {
                let ty = match event.args.as_slice() {
                    [arg] if arg.ty == "Minecraft" && event.behavior == Behavior::Notify => {
                        format_ident!("ClientEvent")
                    }
                    [arg] if arg.ty == "MinecraftServer" && event.behavior == Behavior::Notify => {
                        format_ident!("ServerEvent")
                    }
                    _ => format_ident!("{}{}", family, event.name.to_upper_camel_case()),
                };
                let mut primitive = 0;
                let mut object = 0;
                let params = event.args.iter().enumerate().map(|(field, arg)| {
                    let index = if arg.scalar() {
                        &mut primitive
                    } else {
                        &mut object
                    };
                    let param = parameter(arg, *index, field);
                    *index += 1;
                    param
                });
                let callback = match event.behavior {
                    Behavior::Notify => quote!(notification),
                    Behavior::FirstNonPass => quote!([InteractionResult]),
                    Behavior::FirstNonNull => quote!([Option<InteractionResult>]),
                    _ => quote!([bool]),
                };
                defs.push(quote! {
                    event_api!(#ty, #callback, #kind, #bounds, #stop, args, ['frame, 'local], #(#params),*);
                });
                ty
            });
            let parameters = event
                .args
                .iter()
                .map(|arg| format!("`{}`", arg.name))
                .collect::<Vec<_>>()
                .join(", ");
            let doc = format!(
                "{}.{} from {}. Callback arguments are {parameters}. Policy is `{:?}`.",
                event.owner, event.name, event.module, event.behavior
            );
            let definition = if matches!(event.family(), "ClientTickEvents" | "ServerTickEvents") {
                defs.push(quote! {
                    impl tick::Source<#id> for #ty {
                        const EVENT: &'static Self = &#ty(Key::new(#id, #label));
                    }
                });
                quote!(pub const #name: tick::Tick<#id, #ty> = tick::Tick::new();)
            } else {
                quote!(pub const #name: #ty = #ty(Key::new(#id, #label));)
            };
            families.entry(family).or_default().push(quote! {
                #[doc=#doc]
                #definition
            });
        }
        let owners = families.into_iter().map(|(owner, items)| {
            quote! {
                pub struct #owner;
                impl #owner{#(#items)*}
            }
        });
        sides.push(quote! {
            pub mod #side {
                use super::*;
                #(#defs)*
                #(#owners)*
            }
        });
    }
    let file = syn::parse2(quote!(#(#sides)*))?;
    Ok(format!(
        "// Generated from the validated Fabric callback signatures.\n{}",
        prettyplease::unparse(&file)
    ))
}

/// Java forwards the live objects and primitive bits without a temporary
/// Object[] or boxing. The return value carries both a vote and a revision.
pub fn adapter(event: &Event, layout: Layout) -> String {
    let mut sources = vec![];
    let mut scalars = vec![];
    let mut params = vec![];
    for (index, arg) in event.args.iter().enumerate() {
        let p = format!("a{index}");
        params.push(p.clone());
        if !arg.scalar() {
            sources.push(p);
            continue;
        }
        if arg.by_value {
            scalars.push(if arg.nullable {
                format!("{p} == null ? -1L : {p}.ordinal()")
            } else {
                format!("{p}.ordinal()")
            });
            continue;
        }
        scalars.push(match arg.ty.as_str() {
            "bool" => format!("{p} ? 1L : 0L"),
            "f32" => format!("Float.floatToRawIntBits({p})"),
            "f64" => format!("Double.doubleToRawLongBits({p})"),
            _ => p,
        });
    }
    sources.resize(layout.objects, "null".to_owned());
    scalars.resize(layout.scalars, "0L".to_owned());
    let forwarded = std::iter::once(event.id.to_string())
        .chain(sources)
        .chain(scalars)
        .collect::<Vec<_>>();
    let fire = format!("fire({})", forwarded.join(", "));
    let body = match event.behavior {
        Behavior::Notify => fire,
        Behavior::FirstNonPass | Behavior::FirstNonNull => format!("Interactions.result({fire})"),
        _ => format!("{fire} != 0"),
    };
    format!(
        "case {} -> {}.{}.register(({}) -> {body});",
        event.id,
        event.owner,
        event.name,
        params.join(", ")
    )
}

/// Both halves of the JNI method derive their arity from the same layout.
pub fn export(plan: &Plan) -> TokenStream {
    let body = if plan.events.is_empty() && !plan.probing() {
        TokenStream::new()
    } else {
        let count = plan.layout;
        let objects: Vec<_> = (0..count.objects)
            .map(|i| format_ident!("obj{i}"))
            .collect();
        let scalars: Vec<_> = (0..count.scalars)
            .map(|i| format_ident!("bits{i}"))
            .collect();
        let object_pad = (count.objects..6).map(|_| quote!($public::JObject::null()));
        let scalar_pad = (count.scalars..4).map(|_| quote!(0));
        let filters = (!plan.filters.is_empty()).then(|| {
            quote! {
                #[unsafe(export_name=concat!($symbol,"Counts"))]
                pub extern "system" fn dispatch_counts<'local>(
                    _env:$public::EnvUnowned<'local>, _class:$public::JClass<'local>,
                )->i64 {
                    $public::counts()
                }

                #[unsafe(export_name=concat!($symbol,"Groups"))]
                pub extern "system" fn dispatch_groups<'local>(
                    env:$public::EnvUnowned<'local>, _class:$public::JClass<'local>, event:i32,
                )->$public::jni::objects::JIntArray<'local> {
                    $public::groups(env,event)
                }
            }
        });
        quote! {
            #filters
            #[unsafe(export_name=$symbol)]
            pub extern "system" fn dispatch<'local>(
                env:$public::EnvUnowned<'local>,class:$public::JClass<'local>,event:i32,
                #(#objects:$public::JObject<'local>,)* #(#scalars:i64,)*
            )->i32 {
                $public::dispatch(env,class,event,[#(#objects,)*#(#object_pad,)*],[#(#scalars,)*#(#scalar_pad,)*])
            }
        }
    };
    quote! {
        #[doc(hidden)]
        #[macro_export]
        macro_rules! export_dispatch { ($public:ident, $symbol:literal)=>{#body}; }
    }
}
