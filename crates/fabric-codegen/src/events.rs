//! Generate strongly typed listener signatures from the actual Fabric SAMs.
use crate::{
    Argument, Behavior, Event,
    usage::{Layout, Plan, marker},
};
use anyhow::Result;
use heck::ToUpperCamelCase;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

pub mod model;
mod providers;
pub mod screen;
mod snapshot;

// A selected build can retain an arbitrary subset. Compress adjacent
// IDs only, so a hole between two retained listeners stays unreachable.
fn id_test(ids: &[i32]) -> TokenStream {
    let alternatives = ids
        .chunk_by(|a, b| a.checked_add(1) == Some(*b))
        .map(|run| {
            let start = run[0];
            let end = run[run.len() - 1];
            if start == end {
                quote!(#start)
            } else {
                quote!(#start..=#end)
            }
        });
    quote!(matches!(id, #(#alternatives)|*))
}

pub fn roots(events: &[Event], filters: &crate::filters::Groups) -> Result<TokenStream> {
    use crate::filters::Snapshot;
    let available = Snapshot::union(filters.values().flatten());
    let samples = snapshot::types(available);
    let (return_sample, store_sample) = if available.is_empty() {
        (quote!(), quote!(samples: EventSamples::default()))
    } else {
        (quote!(,samples), quote!(samples))
    };
    let mut cases = vec![];
    let mut roots = BTreeSet::new();
    // A text chain uses a private UTF-16 result slot in place of the ordinary
    // String argument. Its decoder must never convert malformed text to UTF-8.
    let mut permission_ids = Vec::new();
    let mut offline = Vec::new();
    let mut fluid_id = quote!(None);
    let mut item_id = quote!(None);
    let mut text_ids = Vec::new();
    let mut model_ids = vec![];
    for e in events {
        if e.model_factory.is_some() {
            model_ids.push(e.id);
            continue;
        }
        if e.behavior.projected_provider() {
            if e.behavior == Behavior::ItemFluids {
                let id = e.id;
                item_id = quote!(Some(#id));
            } else if e.behavior == Behavior::CombinedFluids {
                let id = e.id;
                fluid_id = quote!(Some(#id));
            } else {
                permission_ids.push(e.id);
                offline.push(e.behavior == Behavior::PrepareOffline);
            }
            continue;
        }
        if e.behavior == Behavior::ChainText {
            text_ids.push(e.id);
            continue;
        }
        let mut decode = vec![];
        for (index, arg) in e.args.iter().filter(|arg| !arg.scalar()).enumerate() {
            if e.behavior == Behavior::ChainPosition && index == 3 {
                decode.push(quote! {
                    let value = inputs.next().unwrap();
                    let output = frame.env_mut()?.cast_local::<jni::objects::JDoubleArray>(value)?;
                    slots[5] = Stored::PositionResult(Auto::new(output));
                });
                continue;
            }
            let ty = format_ident!("{}", arg.ty);
            let read = if arg.ty == "String" {
                quote!({
                    let env = frame.env()?;
                    let string = Auto::new(env.cast_local::<jni::objects::JString>(value)?);
                    Stored::Text(string.try_to_string(&env)?.into())
                })
            } else {
                roots.insert(ty.clone());
                quote!({
                    let raw = frame.env_mut()?.cast_local::<raw::#ty>(value)?;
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
        if e.behavior == Behavior::Consume {
            decode.push(quote! {
                if !inputs.next().unwrap().is_null() {slots[5] = Stored::Consumed;}
            });
        }
        if e.behavior.object_result() {
            // The extra object follows the last input in the compact wire.
            // Reserve the last Rust slot independently of callback arity.
            decode.push(quote! {
                let raw = inputs.next().unwrap();
                let output = frame.env_mut()?.cast_local::<jni::objects::JObjectArray>(raw)?;
                slots[5] = Stored::ObjectResult(Auto::new(output));
            });
        }
        let id = e.id;
        let client = e.client;
        let policy = match e.behavior {
            behavior if behavior.first_object() => format_ident!("FirstNonNull"),
            other => format_ident!("{other:?}"),
        };
        let read = (!available.is_empty()).then(|| {
            let fields = filters.get(&id).map(Snapshot::union).unwrap_or_default();
            let values = snapshot::decode(fields, available);
            quote!(,#values)
        });
        cases.push(quote!(#id=>{#(#decode)* (#client,Policy::#policy #read)}));
    }
    let decode = if cases.is_empty() {
        quote! {let _=(frame,id,inputs,scalars);std::hint::black_box(Err(jni::errors::Error::WrongObjectType))}
    } else {
        let setup = if events.iter().any(|e| {
            !e.behavior.projected_provider()
                && e.model_factory.is_none()
                && e.behavior != Behavior::ChainText
                && e.args.iter().any(|a| !a.scalar())
        }) {
            quote! {let mut inputs=inputs.into_iter();let mut slots=std::array::from_fn(|_|Stored::Empty);}
        } else {
            quote! {let _=(frame,inputs);let slots=std::array::from_fn(|_|Stored::Empty);}
        };
        quote! {
            #setup
            let (client,policy #return_sample)=match id {#(#cases,)* _=>return Err(jni::errors::Error::WrongObjectType)};
            Ok((Self{slots,scalars,#store_sample},client,policy))
        }
    };
    let projected = roots.iter().map(|ty| {
        quote!(
            Self::#ty(_)=>threaded::Root::Object(|proxy|Stored::#ty(View::remote(proxy))),
        )
    });
    let unconfined_ids: Vec<_> = events
        .iter()
        .filter(|e| e.network_delivery() || e.loading_callback() || e.model_factory.is_some())
        .map(|e| e.id)
        .collect();
    let object_chains = events.iter().any(|e| {
        matches!(
            e.behavior,
            Behavior::ChainPosition | Behavior::ChainComponent
        )
    });
    let text_chain = if text_ids.is_empty() {
        quote!(
            pub const fn text_chain(_: i32) -> bool {
                false
            }
        )
    } else {
        let test = id_test(&text_ids);
        quote!(
            pub const fn text_chain(id: i32) -> bool {
                #test
            }
        )
    };
    let loading = events.iter().find(|event| event.loading_callback()).map_or(
        quote!(
            pub const fn resource_preparation(_: i32) -> bool {
                false
            }
        ),
        |event| {
            let id = event.id;
            quote!(pub const fn resource_preparation(event:i32)->bool {event==#id})
        },
    );
    let models = !model_ids.is_empty();
    let predicates = if models {
        let test = id_test(&model_ids);
        quote!(
            pub const fn model_modifier(id: i32) -> bool {
                #test
            }
        )
    } else {
        quote!(
            pub const fn model_modifier(_: i32) -> bool {
                false
            }
        )
    };
    let off_owner = !unconfined_ids.is_empty();
    let unrestricted_delivery = if unconfined_ids.is_empty() {
        quote!(
            pub const fn unconfined_delivery(_: i32) -> bool {
                false
            }
        )
    } else {
        let test = id_test(&unconfined_ids);
        quote!(
            pub const fn unconfined_delivery(id: i32) -> bool {
                #test
            }
        )
    };
    Ok(quote! {
        pub const OBJECT_CHAINS: bool = #object_chains;
        pub const UNCONFINED_EVENTS: bool = #off_owner;
        #loading
        pub const MODEL_MODIFIERS:bool=#models;
        #predicates
        #unrestricted_delivery
        #text_chain
        pub const FLUID_PROVIDER: Option<i32> = #fluid_id;
        pub const ITEM_FLUID_PROVIDER: Option<i32> = #item_id;
        pub const fn permission_kind(id:i32) -> Option<bool> {
            match id {#(#permission_ids=>Some(#offline),)* _=>None}
        }
        #samples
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
        let (side, stop) = if client {
            (
                quote!(client),
                quote!(ClientLifecycleEvents::CLIENT_STOPPING),
            )
        } else {
            (
                quote!(server),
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
            let network = event.network_delivery();
            // INIT and DISCONNECT can have the same parameters. Reuse a
            // signature only if register_local has the same capture bounds.
            let shared = !client || network || event.loading_callback();
            let key = format!("{shape:?}:{:?}:{shared}", event.behavior);
            let ty = kinds.entry(key).or_insert_with(|| {
                let projected = match event.behavior {
                    Behavior::PermissionRequest => Some(("permissions","PermissionChecks")),
                    Behavior::PrepareOffline => Some(("permissions","OfflinePlayers")),
                    Behavior::CombinedFluids => Some(("offers","FluidProviders")),
                    Behavior::ItemFluids=>Some(("offers","ItemFluidProviders")),
                    Behavior::ModelGeometry=>Some(("models","GeometryModifier")),
                    Behavior::ModelOcclusion=>Some(("models","OcclusionModifier")),
                    _ => None,
                };
                if let Some((module,ty)) = projected {
                    let module = format_ident!("{module}");
                    let ty = format_ident!("{ty}");
                    defs.push(quote!(pub use super::#module::#ty;));
                    return ty;
                }
                if event.behavior == Behavior::ChainText {
                    defs.push(quote!(pub use super::text::MessageModifier;));
                    return format_ident!("MessageModifier");
                }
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
                    if event.behavior == Behavior::Consume && field+1 == event.args.len() {
                        let name = format_ident!("arg{field}");
                        return quote!(#name:[bool] => matches!(args.slots[5],fabric_bindings::Stored::Consumed));
                    }
                    if event.behavior == Behavior::ChainPosition && field == 3 {
                        return quote!(arg3: [Option<[f64; 3]>] => chain::position(args.scalars)?);
                    }
                    let index = if arg.scalar() {
                        &mut primitive
                    } else {
                        &mut object
                    };
                    let param = parameter(arg, *index, field);
                    *index += 1;
                    param
                });
                if matches!(event.behavior,Behavior::ChainPosition | Behavior::ChainComponent) {
                    let result = if event.behavior == Behavior::ChainPosition {
                        quote!(Option<[f64; 3]>)
                    } else {
                        quote!(Option<fabric_bindings::Component<'frame,'local>>)
                    };
                    defs.push(quote! {
                        event_api!(#ty, chain [#result], args, ['frame, 'local], #(#params),*);
                    });
                    return ty;
                }
                let callback = match event.behavior {
                    Behavior::Notify => quote!(notification),
                    Behavior::Ordered => quote!([()]),
                    Behavior::FirstTriState => quote!([TriState]),
                    Behavior::FirstNonPass => quote!([InteractionResult]),
                    Behavior::FirstNonNull => quote!([Option<InteractionResult>]),
                    Behavior::FirstEventResult => quote!([EventResult]),
                    Behavior::FirstTooltip => quote!([Option<crate::client::Tooltip<'frame,'local>>]),
                    Behavior::FirstItemStack => quote!([Option<fabric_bindings::ItemStack<'frame,'local>>]),
                    Behavior::FirstAdvancement => quote!([Option<fabric_bindings::Advancement<'frame,'local>>]),
                    Behavior::FirstLootTable => quote!([Option<fabric_bindings::LootTable<'frame,'local>>]),
                    Behavior::FirstSleepingProblem => quote!([Option<BedSleepingProblem>]),
                    Behavior::ChainDirection => quote!([Option<fabric_bindings::Direction>]),
                    _ => quote!([bool]),
                };
                let (kind, bounds) = if shared {
                    (quote!(shared), quote!([Send, Sync]))
                } else {
                    (quote!(client), quote!([]))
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
            let parameters = match event.behavior {
                Behavior::PermissionRequest => "`subject` and `permission`".into(),
                Behavior::PrepareOffline => "`subject`".into(),
                Behavior::ItemFluids | Behavior::CombinedFluids => "`item`".into(),
                Behavior::ModelOcclusion | Behavior::ModelGeometry => {
                    "`id` and the previous Rust decision".into()
                }
                _ => parameters,
            };
            let mut doc = format!(
                "{}.{} from {}. Callback arguments are {parameters}. Policy is `{:?}`.",
                event.owner,
                event
                    .screen_factory
                    .as_ref()
                    .or(event.model_factory.as_ref())
                    .unwrap_or(&event.name),
                event.module,
                event.behavior
            );
            if let Some(replacement) = event.replacement() {
                write!(
                    doc,
                    " Deprecated by Fabric. Prefer `{replacement}` in new code."
                )
                .unwrap();
            }
            if event.behavior == Behavior::ItemFluids {
                doc.push_str(" Register with an ItemKey and listener during common initialization. Fabric combines per-item answers in registration order before ordinary fallback.");
            }
            if event.model_factory.is_some() {
                doc.push_str(" Register during client initialization. Runs on the resource loading thread, in the default phase. Receives no live Java objects.");
            }
            if event.screen_factory.is_some() {
                doc.push_str(" Runs on the client thread. Each screen subscribes at its next initialization or resize.");
                if event.behavior == Behavior::Consume {
                    doc.push_str(" Every listener sees prior consumption. Return true to consume this input without skipping later listeners.");
                }
            }
            if network {
                doc.push_str(" Fabric can call this on Netty. Local listeners require `Send + Sync`. Live Java access returns an error off the game thread.");
            }
            if event.loading_callback() {
                doc.push_str(" Runs synchronously on the resource preparation worker. Use Send Rust state only. Access to Java objects is disabled.");
            } else if event.module == "fabric-rendering-v1" {
                doc.push_str(" Synchronous, on the Minecraft client thread only.");
            }
            if let Some(alias) = &event.alias_owner {
                let alternate = format_ident!("{}", alias.rsplit('.').next().unwrap());
                let docs = format!(
                    "Alias of [`{family}::{name}`]. Both fields share one ordered listener list."
                );
                families.entry(alternate).or_default().push(quote! {
                    #[doc=#docs]
                    pub const #name:#ty=#family::#name;
                });
            }
            let definition = if matches!(event.family(), "ClientTickEvents" | "ServerTickEvents") {
                defs.push(quote! {
                    impl tick::Source<#id> for #ty {
                        const EVENT: &'static Self = &#ty(Key::new(#id, #label));
                    }
                });
                quote!(pub const #name: tick::Tick<#id, #ty> = tick::Tick::new();)
            } else if crate::filters::supports_interaction(event) {
                defs.push(quote! {
                    impl<const SIDE: u8, const HAND: u8, const HELD:bool,const SLOT:u16> action::Source<#id, SIDE, HAND, HELD,SLOT> for #ty {
                        const EVENT: &'static Self = &#ty(action::key::<#id, SIDE, HAND,HELD,SLOT>(#label));
                    }
                });
                quote!(pub const #name: action::Action<#id, #ty> = action::Action::new();)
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
    render_adapter(event, layout, Route::Plain)
}

/// Retire the exact token captured on client ticks or announce a new
/// connection before notifying the registered JOIN observers.
pub fn session_adapter(event: &Event, layout: Layout) -> String {
    let position = match (event.family(), event.name.as_str()) {
        ("ClientPlayConnectionEvents", "JOIN") => return join_adapter(event, layout, false),
        ("ClientPlayConnectionEvents", "DISCONNECT") => 1,
        ("ClientLifecycleEvents", "CLIENT_STOPPING") => 0,
        _ => return adapter(event, layout),
    };
    assert_eq!(
        event.args[position].ty, "Minecraft",
        "unexpected lifecycle argument"
    );
    render_adapter(event, layout, Route::Retire(position))
}

/// Use the same Fabric adapter for lifecycle-only and user-observed JOIN.
pub fn join_adapter(event: &Event, layout: Layout, token_only: bool) -> String {
    assert_eq!(
        (event.family(), event.name.as_str()),
        ("ClientPlayConnectionEvents", "JOIN")
    );
    assert_eq!(event.args[2].ty, "Minecraft");
    render_adapter(event, layout, Route::Join { token_only })
}

/// Only two stable facts distinguish hand interactions. Compile the combinations
/// once per registration. Reading a side or comparing a hand is unnecessary for
/// an event whose subscriptions never select on that fact.
pub fn interaction_adapter(
    event: &Event,
    layout: Layout,
    groups: &[crate::filters::Filter],
) -> String {
    use crate::filters::{Hand, Side};
    let filters: Vec<_> = groups
        .iter()
        .map(|g| g.interaction.expect("validated interaction"))
        .collect();
    let side = filters.iter().any(|g| g.side.is_some());
    let hand = filters.iter().any(|g| g.hand.is_some());
    let mut routes = vec![(Side::Client, Hand::Main)];
    if hand {
        routes.push((Side::Client, Hand::Off));
    }
    if side {
        routes.push((Side::Server, Hand::Main));
        if hand {
            routes.push((Side::Server, Hand::Off));
        }
    }
    let mut outcomes = vec![((1u8 << routes.len()) - 1).to_string()]; // group 0 admits all routes
    let held = filters.iter().any(|filter| filter.held.is_some());
    for filter in filters {
        let mut mask = 0u8;
        for (bit, &(s, h)) in routes.iter().enumerate() {
            if filter.accepts(s, h) {
                mask |= 1 << bit;
            }
        }
        let slot = filter.held.map_or(0, |slot| u32::from(slot) + 1);
        outcomes.push((u32::from(mask) | (slot << 4)).to_string());
    }
    let mut index = Vec::new();
    if side {
        let bit = if hand { 2 } else { 1 };
        index.push(format!("(a1.isClientSide() ? 0 : {bit})"));
    }
    if hand {
        index.push("(a2 == net.minecraft.world.InteractionHand.MAIN_HAND ? 0 : 1)".to_owned());
    }
    let params = format!("{}, {}, {}", event.id, routes.len(), outcomes.join(", "));
    render_adapter(
        event,
        layout,
        Route::Interaction(params, index.join(" | "), held),
    )
}

impl Event {
    // Keep the original fields and invocation semantics for compatibility.
    // The newer callbacks have different signatures or firing conditions.
    fn replacement(&self) -> Option<&'static str> {
        match (self.family(), self.name.as_str()) {
            ("EnchantmentEvents", "MODIFY") => Some("EnchantmentEvents::MODIFY_WITH_LOOKUP"),
            ("ServerChunkEvents", "CHUNK_GENERATE") => Some("ServerChunkEvents::CHUNK_LOAD"),
            ("ServerPlayerEvents", "ALLOW_DEATH") => Some("ServerLivingEntityEvents::ALLOW_DEATH"),
            ("ClientConfigurationConnectionEvents", "READY") => {
                Some("ClientConfigurationConnectionEvents::COMPLETE")
            }
            _ => None,
        }
    }

    pub fn decoration_observer_flag(&self) -> Option<u32> {
        match (self.family(), self.name.as_str()) {
            ("ServerLifecycleEvents", "SERVER_STARTED") => Some(1),
            ("ServerLifecycleEvents", "SERVER_STOPPED") => Some(2),
            _ => None,
        }
    }

    fn held_cleanup(&self) -> Option<(u32, &'static str)> {
        Some(match (self.family(), self.name.as_str()) {
            ("ServerPlayConnectionEvents", "DISCONNECT") => (1, "retire(a1, a0);"),
            ("ServerEntityLevelChangeEvents", "AFTER_PLAYER_CHANGE_LEVEL") => {
                (2, "forget(null, a0, -1);")
            }
            ("ServerLifecycleEvents", "END_DATA_PACK_RELOAD") => (4, "forget(a0, null, -1);"),
            ("ServerLifecycleEvents", "SERVER_STOPPED") => (8, "forget(a0, null, -1);"),
            _ => return None,
        })
    }

    /// A single adapter both invalidates the cache and delivers any
    /// subscribed Rust callback. The flag supports late subscriptions.
    pub fn held_observer_flag(&self) -> Option<u32> {
        self.held_cleanup().map(|(flag, _)| flag)
    }
}

/// Without a subscribed Rust observer this adapter performs only cleanup.
/// Keep its classes on the Java classpath, outside the native argument layout.
pub fn held_lifecycle(event: &Event, layout: Option<Layout>, decorators: bool) -> Option<String> {
    let (flag, mut cleanup) = event.held_cleanup()?;
    if decorators && event.decoration_observer_flag().is_some() {
        cleanup = "Decorators.stopped(a0); forget(a0, null, -1);";
    }
    Some(lifecycle(event, layout, flag, cleanup))
}

/// The held adapter owns SERVER_STOPPED when both features are present.
pub fn decoration_lifecycle(event: &Event, layout: Option<Layout>, held: bool) -> Option<String> {
    let flag = event.decoration_observer_flag()?;
    if held && event.held_observer_flag().is_some() {
        return None;
    }
    let action = if event.name == "SERVER_STARTED" {
        "started(a0);"
    } else {
        "stopped(a0);"
    };
    Some(lifecycle(event, layout, flag, action))
}

fn lifecycle(event: &Event, layout: Option<Layout>, flag: u32, cleanup: &'static str) -> String {
    if let Some(layout) = layout {
        render_adapter(event, layout, Route::Cleanup(flag, cleanup))
    } else {
        let params = (0..event.args.len())
            .map(|i| format!("a{i}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "{}.{}.register(({params}) -> {{ {cleanup} }});",
            event.owner, event.name
        )
    }
}

enum Route {
    Plain,
    Interaction(String, String, bool),
    Cleanup(u32, &'static str),
    Retire(usize),
    Join { token_only: bool },
}

// Map the low result byte back to named constants. Avoid values() and
// its array clone, and reject malformed results rather than replacing them.
fn decision(call: &str, class: &str, names: &[&str], nullable: bool) -> String {
    let mut out = format!("switch ({call}) {{ ");
    if nullable {
        out.push_str("case 0 -> null; ");
    }
    for (index, name) in names.iter().enumerate() {
        write!(
            out,
            "case {} -> {class}.{name}; ",
            index + usize::from(nullable)
        )
        .unwrap();
    }
    out.push_str(r#"default -> throw new LinkageError("Invalid event decision"); }"#);
    out
}

fn render_adapter(event: &Event, layout: Layout, route: Route) -> String {
    if event.model_factory.is_some() {
        return model::render(event, layout);
    }
    if event.behavior.projected_provider() {
        return providers::render(event, layout);
    }
    let mut sources = vec![];
    let mut scalars = vec![];
    let mut params = vec![];
    for (index, arg) in event.args.iter().enumerate() {
        let p = format!("a{index}");
        params.push(p.clone());
        if event.behavior == Behavior::Consume && index + 1 == event.args.len() {
            sources.push(format!("{p} ? Boolean.TRUE : null"));
            continue;
        }
        if event.behavior == Behavior::ChainPosition && index == 3 {
            sources.push("position".into());
            scalars.push("a3 == null ? 0L : 1L".into());
            for axis in ["x", "y", "z"] {
                scalars.push(format!(
                    "a3 == null ? 0L : Double.doubleToRawLongBits(a3.{axis})"
                ));
            }
            continue;
        }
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
    if matches!(&route, Route::Interaction(..)) {
        sources.push("selected.tail".to_owned());
        scalars.push("selected.first".to_owned());
    }
    if matches!(route, Route::Join { token_only: true }) {
        sources.clear();
    }
    if event.behavior.first_object() {
        sources.push("picked".to_owned());
    } else if event.behavior == Behavior::ChainComponent {
        sources.push("modified".to_owned());
    } else if event.behavior == Behavior::ChainText {
        sources[0] = "message".to_owned();
    }
    sources.resize(layout.objects, "null".to_owned());
    scalars.resize(layout.scalars, "0L".to_owned());
    let wire_id = if event.loading_callback() {
        // ModelManager schedules preparation on its own executor. Never expose
        // live game objects even if a resource executor happens to run inline.
        format!("({} | Integer.MIN_VALUE)", event.id)
    } else if event.network_delivery() {
        // Keep the callback shape unchanged. These network callbacks
        // can mark their delivery as off the owning game thread.
        let owner = event
            .args
            .iter()
            .position(|arg| matches!(arg.ty.as_str(), "Minecraft" | "MinecraftServer"))
            .expect("network callback has a game owner");
        format!(
            "(a{owner}.isSameThread() ? {0} : ({0} | Integer.MIN_VALUE))",
            event.id
        )
    } else {
        event.id.to_string()
    };
    let forwarded = std::iter::once(wire_id)
        .chain(sources)
        .chain(scalars)
        .collect::<Vec<_>>();
    let fire = if let Route::Retire(index) = &route {
        let handler = if *index == 0 { "null" } else { "a0" };
        format!(
            "fireSession({}, Session.retire(a{index}, {handler}))",
            forwarded.join(", ")
        )
    } else if matches!(route, Route::Join { .. }) {
        format!(
            "fireSession({}, Session.current(a2, a0).token)",
            forwarded.join(", ")
        )
    } else {
        format!("fire({})", forwarded.join(", "))
    };
    let body = match event.behavior {
        Behavior::PermissionRequest
        | Behavior::PrepareOffline
        | Behavior::CombinedFluids
        | Behavior::ItemFluids => {
            unreachable!()
        }
        Behavior::Notify | Behavior::Ordered => fire,
        Behavior::FirstTriState => decision(
            &fire,
            "net.fabricmc.fabric.api.util.TriState",
            &["DEFAULT", "TRUE", "FALSE"],
            false,
        ),
        Behavior::FirstNonPass | Behavior::FirstNonNull => format!("Interactions.result({fire})"),
        Behavior::FirstTooltip => format!(
            r#"{{
                    var picked = new Object[1];
                    return switch ({fire}) {{
                        case 0 -> null;
                        case 1 -> net.minecraft.client.gui.screens.inventory.tooltip.ClientTooltipComponent.create(
                            net.minecraft.network.chat.Component.literal((String) picked[0]).getVisualOrderText());
                        case 2 -> (net.minecraft.client.gui.screens.inventory.tooltip.ClientTooltipComponent)
                            java.util.Objects.requireNonNull(picked[0]);
                        default -> throw new LinkageError("Invalid tooltip result");
                    }};
                }}"#
        ),
        Behavior::FirstItemStack | Behavior::FirstAdvancement | Behavior::FirstLootTable => {
            let class = match event.behavior {
                Behavior::FirstItemStack => "net.minecraft.world.item.ItemStack",
                Behavior::FirstAdvancement => "net.minecraft.advancements.Advancement",
                Behavior::FirstLootTable => "net.minecraft.world.level.storage.loot.LootTable",
                _ => unreachable!(),
            };
            format!(
                r#"{{
                    var picked = new {class}[1];
                    return switch ({fire}) {{
                        case 0 -> null;
                        case 1 -> java.util.Objects.requireNonNull(picked[0]);
                        default -> throw new LinkageError("Invalid object result");
                    }};
                }}"#
            )
        }
        Behavior::FirstEventResult => decision(
            &fire,
            "net.fabricmc.fabric.api.util.EventResult",
            &["PASS", "ALLOW", "DENY"],
            false,
        ),
        Behavior::FirstSleepingProblem => decision(
            &fire,
            "net.minecraft.world.entity.player.Player.BedSleepingProblem",
            &["TOO_FAR_AWAY", "OBSTRUCTED", "OTHER_PROBLEM", "NOT_SAFE"],
            true,
        ),
        Behavior::ChainComponent => {
            let current = event
                .args
                .iter()
                .position(|arg| arg.ty == "Component")
                .expect("validated component");
            let guard = if event.family() == "ServerMessageDecoratorEvent" {
                "\n                    if (!Decorators.active(a0)) return a1;"
            } else {
                ""
            };
            format!(
                r#"{{{guard}
                    var modified = new net.minecraft.network.chat.Component[1];
                    return switch ({fire}) {{
                        case 0 -> a{current};
                        case 1 -> java.util.Objects.requireNonNull(modified[0]);
                        default -> throw new LinkageError("Invalid component result");
                    }};
                }}"#
            )
        }
        Behavior::ChainPosition => format!(
            r#"{{
                    double[] position = new double[3];
                    return switch ({fire}) {{
                        case 0 -> a3;
                        case 1 -> new net.minecraft.world.phys.Vec3(position[0], position[1], position[2]);
                        case 2 -> null;
                        default -> throw new LinkageError("Invalid wake position");
                    }};
                }}"#
        ),
        Behavior::ChainText => format!(
            r#"{{
                    char[][] message = {{a0.toCharArray()}};
                    return switch ({fire}) {{
                        case 0 -> a0;
                        case 1 -> new String(message[0]);
                        default -> throw new LinkageError("Invalid message result");
                    }};
                }}"#
        ),
        Behavior::ChainDirection => decision(
            &fire,
            "net.minecraft.core.Direction",
            &["DOWN", "UP", "NORTH", "SOUTH", "WEST", "EAST"],
            true,
        ),
        _ => format!("{fire} != 0"),
    };
    if event.loading_callback() {
        // Fabric grants transitive access to BuiltInBlockModels.Builder in the
        // running game. The original compiler classpath still hides it. Link an
        // ordinary typed SAM once at installation without naming that private
        // class in Java source or adapting a method handle on every callback.
        let owner = &event.owner;
        let descriptor = crate::parse::MODEL_DESCRIPTOR;
        let method = crate::parse::MODEL_METHOD;
        return format!(
            r#"case {} -> {{
                    class ModelDispatch {{
                        static void prepare(Object a0) {{ {body}; }}
                    }}
                    {owner} handler;
                    try {{
                        var lookup = java.lang.invoke.MethodHandles.lookup();
                        var signature = java.lang.invoke.MethodType.fromMethodDescriptorString(
                                "{descriptor}", {owner}.class.getClassLoader());
                        var direct = lookup.findStatic(ModelDispatch.class, "prepare",
                                java.lang.invoke.MethodType.methodType(void.class, Object.class));
                        var factory = java.lang.invoke.LambdaMetafactory.metafactory(
                                lookup, "{method}", java.lang.invoke.MethodType.methodType({owner}.class),
                                signature, direct, signature);
                        handler = ({owner}) factory.getTarget().invokeExact();
                    }} catch (Throwable cause) {{
                        throw new LinkageError("Cannot link Fabric model preparation", cause);
                    }}
                    {owner}.EVENT.register(handler);
                }}"#,
            event.id
        );
    }
    if let Some(name) = &event.screen_factory {
        let guarded = match event.behavior {
            Behavior::Ordered => format!("if (game != null && game.isSameThread()) {body};"),
            Behavior::StopOnFalse => {
                format!("return game == null || !game.isSameThread() || {body};")
            }
            Behavior::Consume => format!("return game != null && game.isSameThread() && {body};"),
            _ => unreachable!("unsupported per-screen callback"),
        };
        return format!(
            "{}.{name}(screen).register(({}) -> {{ var game = net.minecraft.client.Minecraft.getInstance(); {guarded} }});",
            event.owner,
            params.join(", ")
        );
    }
    if event.module == "fabric-rendering-v1" {
        let guarded = match event.behavior {
            Behavior::Ordered => format!("if (game != null && game.isSameThread()) {body};"),
            Behavior::StopOnFalse | Behavior::AllTrue => {
                format!("return game == null || !game.isSameThread() || {body};")
            }
            Behavior::FirstTooltip => {
                format!("if (game == null || !game.isSameThread()) return null; {body}")
            }
            _ => unreachable!("unsupported renderer callback"),
        };
        return format!(
            "case {} -> {}.{}.register(({}) -> {{ var game = net.minecraft.client.Minecraft.getInstance(); {guarded} }});",
            event.id,
            event.owner,
            event.name,
            params.join(", ")
        );
    }
    if let Route::Cleanup(flag, cleanup) = route {
        assert_eq!(event.behavior, Behavior::Notify);
        return format!(
            "{}.{}.register(({}) -> {{ {cleanup} if ((observers & {flag}) != 0) {body}; }});",
            event.owner,
            event.name,
            params.join(", ")
        );
    }
    if let Route::Interaction(groups, index, held) = route {
        let choose = if held {
            "if (selected != null) selected = selected.choose(a0, a1, a2);\n                        "
        } else {
            ""
        };
        return format!(
            "case {} -> {{
                    var routes = new Routes({groups});
                    {}.{}.register(({}) -> {{
                        var selected = routes.current()[{index}];
                        {choose}if (selected == null) return net.minecraft.world.InteractionResult.PASS;
                        return {body};
                    }});
                }}",
            event.id,
            event.owner,
            event.name,
            params.join(", ")
        );
    }
    if event.replacement().is_some() {
        // Suppress only the lookup of this pinned, deprecated Fabric field.
        return format!(
            r#"case {} -> {{
                    @SuppressWarnings("deprecation")
                    var legacy = {}.{};
                    legacy.register(({}) -> {body});
                }}"#,
            event.id,
            event.owner,
            event.name,
            params.join(", ")
        );
    }
    format!(
        "case {} -> {}.{}.register(({}) -> {body});",
        event.id,
        event.owner,
        event.name,
        params.join(", ")
    )
}

// Keep the optional server ABI in the same generated macro as the event
// layout. The discovery build still exports both ordinary entrypoints.
fn server_exports(plan: &Plan) -> TokenStream {
    let revisions = plan.server_revisions();
    let suffix = if revisions { "WithEvents" } else { "" };
    let command_result = if revisions { quote!(i64) } else { quote!(i32) };
    let play_result = revisions.then(|| quote!(-> i32));
    let pack = revisions.then(|| {
        quote! {
            .map(|value| (i64::from($public::subscriptions()) << 32) | i64::from(value as u32))
        }
    });
    let revision = revisions.then(|| quote!(.map(|()| $public::subscriptions())));
    let play = (plan.probing() || plan.includes("server.play")).then(|| {
        quote! {
            // SAFETY: the loader checks the selected JNI name and descriptor.
            #[unsafe(export_name = concat!($play, #suffix))]
            pub extern "system" fn play<'local>(
                mut env: $public::EnvUnowned<'local>,
                class: $public::JClass<'local>,
                context: $public::JObject<'local>,
                slot: i32,
                token: i64,
                data: $public::jni::objects::JByteArray<'local>,
            ) #play_result {
                env.with_env(|env| $public::dispatch_play(env, class, context, slot, token, data) #revision)
                    .resolve::<$public::jni::errors::ThrowRuntimeExAndDefault>()
            }
        }
    });
    let command = (plan.probing() || plan.includes("server.commands")).then(|| {
        quote! {
            // SAFETY: the loader checks the selected JNI name and descriptor.
            #[unsafe(export_name = concat!($command, #suffix))]
            pub extern "system" fn command<'local>(
                mut env: $public::EnvUnowned<'local>,
                class: $public::JClass<'local>,
                context: $public::JObject<'local>,
                action: i32,
                literal: $public::jni::objects::JString<'local>,
                args: $public::jni::objects::JString<'local>,
            ) -> #command_result {
                env.with_env(|env| $public::dispatch_command(env, class, context, action, literal, args) #pack)
                    .resolve::<$public::jni::errors::ThrowRuntimeExAndDefault>()
            }
        }
    });
    quote! { #play #command }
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
        let (session_parameter, token) = if plan.scoped_ticks() {
            (
                quote!(session:i64,),
                quote!(::core::option::Option::Some(session)),
            )
        } else {
            (quote!(), quote!(::core::option::Option::None))
        };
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
                #session_parameter
            )->i32 {
                $public::dispatch(env,class,event,[#(#objects,)*#(#object_pad,)*],[#(#scalars,)*#(#scalar_pad,)*],#token)
            }
        }
    };
    let server = server_exports(plan);
    quote! {
        #[doc(hidden)]
        #[macro_export]
        macro_rules! export_dispatch {
            ($public:ident, $symbol:literal, $command:literal, $play:literal) => {
                #body
                #server
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{Mode, Selection};

    fn selected(event: &str) -> Result<Plan> {
        Selection::new(Mode::Selected, BTreeSet::from([format!("event.{event}")])).plan()
    }

    #[test]
    fn event_id_runs_keep_gaps_between_selected_callbacks() {
        let actual = super::id_test(&[1, 2, 3, 6, 10, 11, 13]);
        assert_eq!(
            actual.to_string(),
            quote::quote!(matches!(id, 1i32..=3i32 | 6i32 | 10i32..=11i32 | 13i32)).to_string()
        );
    }

    #[test]
    fn login_query_keeps_the_sender_and_owner_thread_check() -> Result<()> {
        let plan = selected("ServerLoginConnectionEvents.QUERY_START")?;
        assert_eq!(plan.events.len(), 1);
        assert_eq!(plan.layout.objects, 4);
        assert_eq!(plan.layout.scalars, 0);
        assert!(plan.has_type("LoginPacketSender") && plan.has_type("LoginSynchronizer"));
        assert!(!plan.has_type("PacketSender") && !plan.has_type("Minecraft"));
        let source = adapter(&plan.events[0], plan.layout);
        assert!(source.contains("a1.isSameThread()"));
        assert!(source.contains("a0, a1, a2, a3"));
        assert!(!source.contains("SuppressWarnings"));
        Ok(())
    }

    #[test]
    fn compatibility_callbacks_use_their_own_fabric_fields() -> Result<()> {
        for (name, expected) in [
            ("ServerPlayerEvents.ALLOW_DEATH", Behavior::StopOnFalse),
            ("ServerChunkEvents.CHUNK_GENERATE", Behavior::Notify),
            (
                "ClientConfigurationConnectionEvents.READY",
                Behavior::Notify,
            ),
        ] {
            let plan = selected(name)?;
            assert_eq!(plan.events.len(), 1);
            let event = &plan.events[0];
            assert_eq!(event.behavior, expected);
            let source = adapter(event, plan.layout);
            assert!(source.contains(&format!("{name};")));
            assert!(source.contains("legacy.register("));
            assert_eq!(source.contains("isSameThread()"), event.client);
        }
        Ok(())
    }

    #[test]
    fn provider_layout_follows_the_wire_instead_of_erased_sam_types() -> Result<()> {
        for (event, api) in [
            ("PermissionEvents.ON_REQUEST", "permission.cast("),
            ("PermissionEvents.PREPARE_OFFLINE_PLAYER", "mutable.set("),
            (
                "FluidStorage.COMBINED_ITEM_API_PROVIDER",
                ".combinedItemApiProvider(target)",
            ),
            (
                "FluidStorage.GENERAL_COMBINED_PROVIDER",
                "ContentItemFluids.find(",
            ),
        ] {
            let plan = selected(event)?;
            let fluid = event.starts_with("FluidStorage.");
            let lanes = if fluid { 2 } else { 3 };
            assert_eq!((plan.layout.objects, plan.layout.scalars), (lanes, lanes));
            assert_eq!(plan.events.len(), 1);
            let src = adapter(&plan.events[0], plan.layout);
            assert_eq!(src.matches("fire(").count(), 1);
            assert!(src.contains(api));
            assert!(!src.contains("server,") && !src.contains(", context,"));
            assert!(!plan.has_type("MinecraftServer"));
            assert!(!plan.has_type("PermissionNode"));
            assert!(!plan.has_type("ContainerItemContext"));
            assert_eq!(plan.includes("content.item_fluids"), fluid);
            assert!(!plan.includes("server.commands"));
        }
        Ok(())
    }

    #[test]
    fn erased_data_callbacks_select_their_exact_result_and_registry() -> Result<()> {
        for ty in ["LootTable", "Advancement"] {
            let other = if ty == "Advancement" {
                "LootTable"
            } else {
                "Advancement"
            };
            let replace = selected(&format!("{ty}Events.REPLACE"))?;
            assert!(replace.has_type(ty));
            assert!(!replace.has_type(other));
            let java = adapter(&replace.events[0], replace.layout);
            assert!(java.contains(&format!(".{ty}[1]")));
            assert!(java.contains("case 0 -> null"));
            assert_eq!(java.matches("fire(").count(), 1);
            let all = selected(&format!("{ty}Events.ALL_LOADED"))?;
            assert!(all.has_type(&format!("{ty}Registry")));
            assert!(!all.has_type(&format!("{other}Registry")));
            assert_eq!(all.events[0].behavior, Behavior::Ordered);
        }
        let data = selected("LootTableEvents.MODIFY_DROPS")?;
        assert!(data.has_type("LootDrops"));
        assert!(!data.has_type("TooltipLines"));
        assert!(!data.includes("content.item_fluids"));
        Ok(())
    }

    #[test]
    fn item_clicks_only_keep_selected_arguments_and_decision() -> Result<()> {
        let plan = selected("ItemClickBehaviorCallback.EVENT")?;
        assert_eq!(plan.events.len(), 1);
        assert_eq!((plan.layout.objects, plan.layout.scalars), (5, 1));
        for ty in [
            "Slot",
            "SlotAccess",
            "ClickAction",
            "ItemStack",
            "Player",
            "EventResult",
        ] {
            assert!(plan.has_type(ty), "{ty}");
        }
        assert!(!plan.has_type("TriState"));
        let src = adapter(&plan.events[0], plan.layout);
        assert!(src.contains("a4.ordinal()") && src.contains("EventResult.DENY"));
        let enchant = selected("EnchantmentEvents.ALLOW_ENCHANTING")?;
        assert_eq!((enchant.layout.objects, enchant.layout.scalars), (2, 1));
        assert!(enchant.has_type("TriState"));
        assert!(!enchant.has_type("EventResult"));
        assert!(adapter(&enchant.events[0], enchant.layout).contains("TriState.DEFAULT"));
        Ok(())
    }

    #[test]
    fn ordered_mutations_preserve_distinct_list_views() -> Result<()> {
        let callbacks = [
            ("ItemTooltipCallback.EVENT", "TooltipLines"),
            ("BlockTransformerEvents.MODIFY", "BlockTransforms"),
        ];
        for (event, view) in callbacks {
            let plan = selected(event)?;
            assert_eq!(plan.events[0].behavior, Behavior::Ordered);
            for ty in ["ChannelList", "TooltipLines", "BlockTransforms"] {
                assert_eq!(plan.has_type(ty), ty == view);
            }
        }
        Ok(())
    }

    #[test]
    fn channel_views_are_not_ordinary_list_results() -> Result<()> {
        let plan = selected("ServerboundPlayChannelEvents.REGISTER")?;
        assert!(plan.has_type("ChannelList"));
        assert!(!plan.has_type("Instant") && !plan.has_type("GameProfile"));
        assert!(adapter(&plan.events[0], plan.layout).contains("a2.isSameThread()"));
        let mut api = crate::projection();
        assert!(crate::usage::class_for(&api, "java.util.List").is_none());
        let view = api.classes.get_mut("ChannelList").unwrap();
        assert!(view.callback_view("ChannelList", &plan.events));
        assert!(!view.callback_view("ChannelList", &[]));
        view.members.push("size".into());
        assert!(!view.callback_view("ChannelList", &plan.events));
        view.members.clear();
        view.java = "unverified.List".into();
        assert!(!view.callback_view("ChannelList", &plan.events));
        Ok(())
    }

    #[test]
    fn received_chat_preserves_optional_sender_and_signed_message() -> Result<()> {
        for event in ["ALLOW_CHAT", "CHAT", "CHAT_CANCELED"] {
            let plan = selected(&format!("ClientReceiveMessageEvents.{event}"))?;
            assert_eq!(plan.layout.objects, 5);
            assert_eq!(plan.layout.scalars, 0);
            assert!(plan.has_type("Instant") && plan.has_type("GameProfile"));
            assert!(!plan.has_type("ChannelList"));
            let e = &plan.events[0];
            assert!(!e.network_delivery() && e.client);
            assert_eq!(
                e.behavior,
                if event == "ALLOW_CHAT" {
                    Behavior::AllTrue
                } else {
                    Behavior::Notify
                }
            );
            assert_eq!(
                e.args.iter().map(|a| a.nullable).collect::<Vec<_>>(),
                [false, true, true, false, false]
            );
        }
        Ok(())
    }

    #[test]
    fn sleep_adapters_only_retain_their_own_decisions() -> Result<()> {
        for (name, result, class) in [
            ("ALLOW_BED", "EventResult", "EventResult.ALLOW"),
            ("ALLOW_NEARBY_MONSTERS", "EventResult", "EventResult.DENY"),
            (
                "ALLOW_SLEEPING",
                "BedSleepingProblem",
                "BedSleepingProblem.NOT_SAFE",
            ),
            ("MODIFY_SLEEPING_DIRECTION", "Direction", "Direction.EAST"),
        ] {
            let plan = selected(&format!("EntitySleepEvents.{name}"))?;
            let source = adapter(&plan.events[0], plan.layout);
            assert_eq!(source.matches("fire(").count(), 1);
            assert!(source.contains(class));
            assert!(!source.contains("values()"));
            for value in [
                "InteractionResult",
                "BedSleepingProblem",
                "EventResult",
                "Direction",
            ] {
                assert_eq!(plan.has_type(value), value == result);
            }
            if result == "Direction" {
                assert_eq!(plan.layout.scalars, 1);
                assert!(source.contains("a2 == null ? -1L : a2.ordinal()"));
                assert_eq!(
                    crate::catalog().values["Direction"],
                    ["DOWN", "UP", "NORTH", "SOUTH", "WEST", "EAST"]
                );
            }
        }
        Ok(())
    }

    #[test]
    fn live_components_and_nullable_positions_have_disjoint_lanes() -> Result<()> {
        for name in ["MODIFY_GAME", "MODIFY_TITLE", "MODIFY_SUBTITLE"] {
            let plan = selected(&format!("ClientReceiveMessageEvents.{name}"))?;
            assert_eq!(
                plan.layout,
                Layout {
                    objects: 2,
                    scalars: usize::from(name == "MODIFY_GAME")
                }
            );
            assert!(plan.has_type("Component"));
            let body = adapter(&plan.events[0], plan.layout);
            assert_eq!(body.matches("fire(").count(), 1);
            assert!(body.contains("case 0 -> a0;") && body.contains("modified[0]"));
            assert!(!body.contains("getString"));
        }
        let plan = selected("EntitySleepEvents.MODIFY_WAKE_UP_POSITION")?;
        assert_eq!(
            plan.layout,
            Layout {
                objects: 4,
                scalars: 4
            }
        );
        assert!(!plan.has_type("Vec3"));
        let body = adapter(&plan.events[0], plan.layout);
        assert_eq!(body.matches("fire(").count(), 1);
        assert_eq!(body.matches("Double.doubleToRawLongBits").count(), 3);
        assert!(body.contains("case 0 -> a3;") && body.contains("case 2 -> null;"));
        Ok(())
    }

    #[test]
    fn text_chains_reuse_the_input_slot_only_for_the_selected_modifier() -> Result<()> {
        for name in ["MODIFY_CHAT", "MODIFY_COMMAND"] {
            let plan = selected(&format!("ClientSendMessageEvents.{name}"))?;
            assert_eq!(
                plan.layout,
                Layout {
                    objects: 1,
                    scalars: 0
                }
            );
            assert_eq!(plan.events.len(), 1);
            let event = &plan.events[0];
            assert_eq!(event.behavior, Behavior::ChainText);
            assert!(event.client);
            assert!(!plan.has_type("Component"));
            assert!(!plan.has_type("GameProfile"));
            let source = adapter(event, plan.layout);
            assert_eq!(source.matches("fire(").count(), 1);
            assert_eq!(source.matches("a0.toCharArray()").count(), 1);
            assert!(source.contains("case 0 -> a0;"));
            assert!(source.contains("case 1 -> new String(message[0]);"));
            let body = roots(&plan.events, &Default::default())?.to_string();
            assert!(!body.contains("try_to_string"));
        }
        for name in ["ALLOW_CHAT", "CHAT_CANCELED", "COMMAND"] {
            let plan = selected(&format!("ClientSendMessageEvents.{name}"))?;
            assert!(!adapter(&plan.events[0], plan.layout).contains("char[][]"));
        }
        Ok(())
    }

    #[test]
    fn pick_result_storage_is_local_to_the_selected_callback() -> Result<()> {
        for (name, count) in [("BLOCK", 4), ("ENTITY", 3)] {
            let plan = selected(&format!("PlayerPickItemEvents.{name}"))?;
            assert_eq!(
                plan.layout,
                Layout {
                    objects: count,
                    scalars: 1
                }
            );
            assert!(plan.has_type("ItemStack"));
            assert!(!plan.has_type("InteractionResult"));
            assert!(!plan.includes("table.items"));
            let source = adapter(&plan.events[0], plan.layout);
            assert_eq!(source.matches("fire(").count(), 1);
            assert_eq!(
                source
                    .matches("new net.minecraft.world.item.ItemStack[1]")
                    .count(),
                1
            );
            assert!(source.contains(", picked,"));
        }
        let ordinary = selected("ServerPlayerEvents.JOIN")?;
        assert!(!adapter(&ordinary.events[0], ordinary.layout).contains("picked"));
        Ok(())
    }
}
