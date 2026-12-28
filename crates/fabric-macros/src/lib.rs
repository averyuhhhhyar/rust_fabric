//! The macro emits a concrete trait query. The compiler resolves the impls,
//! even when they live outside the module that declares the mod.
mod assets;
mod data;
mod hooks;
use heck::ToKebabCase;
use proc_macro::TokenStream;
use proc_macro2::{Literal, TokenStream as Tokens};
use quote::quote;
use std::collections::BTreeMap;
use syn::{Error, ItemStruct, LitStr, parse::Parser};

/// Declare a typed item key with packaged resources. Use a model reference,
/// texture or handheld texture and zero or more language entries, or just
/// language entries. All arguments must be literals.
#[proc_macro]
pub fn item(input: TokenStream) -> TokenStream {
    assets::item
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Declare a typed block key. A texture generates a uniform cube and a
/// blockstate. A model references an existing block model. Add `item = true`
/// to generate the matching item definition for a registered block item.
/// Use `drop = "self"` or a qualified item ID for a generated loot table.
/// Optional `drop_count` sets a fixed amount. With `silk_touch = true` the
/// vanilla Silk Touch predicate selects the block item instead.
/// Add `mineable = Pickaxe(Iron)` to enforce the matching tool and a
/// minimum tier for drops. Omit the tier for any tool of that kind.
#[proc_macro]
pub fn block(input: TokenStream) -> TokenStream {
    assets::block
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Declare a typed mob key with language entries for its display name.
#[proc_macro]
pub fn mob(input: TokenStream) -> TokenStream {
    assets::mob
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Package a flat Overworld-type dimension. Specify one biome and a nonempty
/// list of positive `(height, block)` pairs ordered from bottom to top.
/// Biome decoration defaults to off. Set `features = true` to enable it.
/// The resulting key can be passed to a command without holding a level.
#[proc_macro]
pub fn flat_dimension(input: TokenStream) -> TokenStream {
    data::flat_dimension
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Package a simple block feature and its surface placement. Choose the
/// block to place, supporting block or tag (`on`) and attempts per chunk.
/// The target and the cell above it must both be air.
#[proc_macro]
pub fn surface_scatter(input: TokenStream) -> TokenStream {
    data::surface_scatter
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Package a vanilla ore feature and its placement. Supply a qualified
/// `block`, a replacement block or `"#namespace:tag"`, vein `size`, placement
/// `attempts` per chunk and inclusive absolute `height`. A declaration alone
/// leaves biome selection to data packs or `PlacedFeatureKey::underground_ore`.
#[proc_macro]
pub fn ore(input: TokenStream) -> TokenStream {
    data::ore
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Package a vanilla recipe declared in linked Rust code. Supply a qualified ID,
/// a result and exactly one recipe form. Shaped recipes take line literals and
/// a symbol-to-ingredient map. Tags start with `#`. A literal `unlock` ingredient
/// adds a recipe-book advancement. For compound ingredients use `AnyOf`,
/// `AllOf`, `Except` or `Components`. Fabric API decodes them on reload.
#[proc_macro]
pub fn recipe(input: TokenStream) -> TokenStream {
    data::recipe
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Generate a one-pool loot table with weighted items and optional empty draws.
/// Supply `context = Chest` or `context = Empty` and an `entries` list. See
/// the content module for roll ranges, counts and resource conditions.
#[proc_macro]
pub fn loot_table(input: TokenStream) -> TokenStream {
    data::loot::table
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Register a built-in resource or data pack during common initialization.
/// Use a mod-owned identifier and Optional, DefaultEnabled or AlwaysEnabled.
#[proc_macro]
pub fn builtin_pack(input: TokenStream) -> TokenStream {
    data::builtin_pack
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Declare ordered mod-dependent directories for Fabric pack overlays.
/// See the content module for base files and condition syntax.
#[proc_macro]
pub fn pack_overlays(input: TokenStream) -> TokenStream {
    data::overlays::parse
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Package a vanilla advancement. Supply a qualified ID and named criteria.
/// Each requirement group accepts any listed criterion. All groups must pass.
/// See the content module for supported triggers, display options and rewards.
#[proc_macro]
pub fn advancement(input: TokenStream) -> TokenStream {
    data::advancement
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Package an additive item tag. List item IDs or other tags prefixed with `#`.
#[proc_macro]
pub fn item_tag(input: TokenStream) -> TokenStream {
    data::item_tag
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Package an additive block tag. List block IDs or other tags prefixed with `#`.
#[proc_macro]
pub fn block_tag(input: TokenStream) -> TokenStream {
    data::block_tag
        .parse(input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

macro_rules! java_hook {
    ($name:ident,$action:literal,$doc:literal) => {
        #[doc=$doc]
        #[proc_macro_attribute]
        pub fn $name(args: TokenStream, item: TokenStream) -> TokenStream {
            hooks::expand(
                $action,
                args.into(),
                syn::parse_macro_input!(item as syn::ItemFn),
            )
            .unwrap_or_else(Error::into_compile_error)
            .into()
        }
    };
}
java_hook!(
    custom_event,
    "event",
    r#"Publish a Fabric event interface backed by a synchronous Rust listener.

The generated Java interface exposes the static field `EVENT` and the
static method `fire`. Java consumers subscribe through `EVENT.register`.
Use `java_method` with the generated class and name `fire` to invoke it
from a Rust callback holding a `Java` context. Calling the annotated
function directly runs only the Rust listener.

Use a void listener for notifications. Boolean listeners must declare
their continuation policy. A list of phases must include `fabric:default`
exactly once. Keep Java references within the synchronous call."#
);
java_hook!(
    java_export,
    "export",
    r#"Export a synchronous Rust function as a public static Java method.

`abi = "panama"` supports primitive values and borrowed numeric slices.
By default arrays are copied through private native memory. Use
`segments = "methodName"` for a second Java overload taking caller-owned,
confined native MemorySegments. The Rust borrow ends on return. A writable
slice must never overlap another argument or any concurrent use.

```compile_fail
#[fabric::java_export(class = "example.Borrow", abi = "panama", segments = "store")]
fn store(data: &'static [i32]) {}
```"#
);
java_hook!(
    mixin,
    "mixin",
    "Generate a Fabric mixin handler backed by a Rust callback."
);
java_hook!(
    java_method,
    "reflect",
    r#"Bind a Java method, field or constructor with a typed Rust signature.

Use `descriptor` to select an overload when a `JObject` erases its Java type.
For a varargs target with one argument per declared parameter, the final
`JObject` must hold the whole array. For example, pass an `int[]` for
`IntStream.of` with `descriptor = "([I)Ljava/util/stream/IntStream;"`.
For a single object in an `Object...` slot, pass a one-element `Object[]`.
An array reference preserves its identity and a null reference stays null."#
);

/// Declare the mod's root type. All metadata is optional.
#[proc_macro_attribute]
pub fn init(args: TokenStream, item: TokenStream) -> TokenStream {
    expand(args.into(), syn::parse_macro_input!(item as ItemStruct))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

fn expand(args: Tokens, item: ItemStruct) -> syn::Result<Tokens> {
    let ty = &item.ident;
    let error = |msg: &str| Error::new_spanned(ty, msg);
    if !item.generics.params.is_empty() {
        return Err(error("a mod must have one concrete root type"));
    }

    let mut meta = BTreeMap::new();
    syn::meta::parser(|key| {
        let ident = key
            .path
            .get_ident()
            .ok_or_else(|| key.error("expected metadata key"))?;
        let name = ident.to_string();
        match name.as_str() {
            "id" | "group" | "artifact" | "name" | "description" | "license" | "version" => (),
            "entrypoints" => {
                return Err(key.error("entrypoints are inferred from initializer traits"));
            }
            _ => return Err(key.error("unsupported Fabric metadata key")),
        }
        let value = key.value()?.parse::<LitStr>()?.value();
        if value.trim().is_empty() || meta.insert(name, value).is_some() {
            return Err(key.error("expected a nonempty, unique metadata setting"));
        }
        Ok(())
    })
    .parse2(args)?;
    let package =
        std::env::var("CARGO_PKG_NAME").map_err(|_| error("missing Cargo package name"))?;
    let id = meta
        .entry("id".into())
        .or_insert_with(|| package.to_kebab_case())
        .clone();
    if !(2..=64).contains(&id.len())
        || !id.as_bytes()[0].is_ascii_lowercase()
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(error("Fabric id must match [a-z][a-z0-9_-]{1,63}"));
    }
    let group = meta
        .entry("group".into())
        .or_insert_with(|| "dev.rustfabric".into());
    if !group.split('.').all(|part| {
        part.starts_with(|c: char| c.is_ascii_alphabetic())
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    }) {
        return Err(error("group must be a dotted Java package"));
    }
    // Keep the escaping injective, including for foo-bar vs foo_bar.
    let namespace = format!("{group}.{}", id.replace('_', "_1").replace('-', "_0"));
    let client_api = format!("{namespace}.ClientApi");
    let content_api = format!("{namespace}.ContentApi");
    let mob_api = format!("{namespace}.ContentMobApi");
    let prefix = namespace.replace('_', "_1").replace('.', "_");
    let class = ty.to_string();
    if !class
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(error("expected an ASCII mod type name"));
    }
    meta.insert("package".into(), package);
    meta.insert("namespace".into(), namespace);
    meta.insert("class".into(), class);
    meta.insert("symbol".into(), format!("rustfabric_{prefix}_initialize"));
    let initialize = &meta["symbol"];
    let vulkan = format!("rustfabric_{prefix}_vulkan_v4");
    let dispatch = format!("Java_{prefix}_NativeBridge_dispatch");
    let command = format!("Java_{prefix}_NativeBridge_commandDispatch");
    let play = format!("Java_{prefix}_NativeBridge_playDispatch");
    let record = format!("rustfabric_{prefix}_metadata");
    let json = serde_json::to_vec(&meta).map_err(|e| error(&e.to_string()))?;
    let len = json.len() + 9;
    let mut bytes = b"RFM2\0".to_vec();
    bytes.extend((json.len() as u32).to_le_bytes());
    bytes.extend(json);
    let data = Literal::byte_string(&bytes);
    Ok(quote! {
        #item
        const _: () = {
            // Cargo tracks this in the mod crate, even when a source archive
            // preserves timestamps. Nothing is exported or required by rust-analyzer.
            let _ = ::core::option_env!("RUST_FABRIC_MOD_INPUT");
            use ::fabric::__private as rf;
            #[allow(unused_imports)]
            use rf::Missing as _;
            const ENTRIES: rf::Entries = [
                rf::Probe::<#ty>::MAIN,
                rf::Probe::<#ty>::CLIENT,
                rf::Probe::<#ty>::SERVER,
                rf::Probe::<#ty>::PRE_LAUNCH,
            ];
            const FLAGS: u8 = rf::flags(&ENTRIES);
            const _: () = assert!(FLAGS != 0, "#[fabric::init] requires at least one initializer trait");

            // SAFETY: all exported names are derived from the mod's unique namespace.
            // The metadata is a fixed byte array without pointers or relocations.
            #[used]
            #[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__rfmeta"))]
            #[cfg_attr(not(target_os = "macos"), unsafe(link_section = ".rfmeta"))]
            #[unsafe(export_name = #record)]
            pub static METADATA: [u8; #len + 4 + rf::SELECTION.len()] = {
                let mut record = [0; #len + 4 + rf::SELECTION.len()];
                let (head,tail)=record.split_at_mut(#len);
                head.copy_from_slice(#data);
                let (length,selection)=tail.split_at_mut(4);
                length.copy_from_slice(&(rf::SELECTION.len() as u32).to_le_bytes());
                selection.copy_from_slice(rf::SELECTION);
                record[4] = FLAGS;
                record
            };

            // SAFETY: matches the generated Panama (int) -> int descriptor.
            #[unsafe(export_name = #initialize)]
            pub extern "C" fn initialize(kind: i32) -> i32 {
                rf::initialize(&ENTRIES, kind, #id)
            }

            // SAFETY: the Java and Rust signatures both derive from the same
            // selected event layout. Empty mods export no JNI method.
            rf::export_dispatch!(rf, #dispatch, #command, #play);
            // Compile these adapters only when the linked mod uses the
            // corresponding API. The regular export macro owns both ABIs.
            rf::if_content_mob_predicate! {
                #[::fabric::java_export(class = #mob_api, abi = "panama", name = "canSpawn")]
                fn __rf_can_spawn(slot: i32, x: i32, y: i32, z: i32, sea_level: i32, brightness: i32, generation: i32) -> i32 {
                    rf::mob_predicate(slot, x, y, z, sea_level, brightness, generation)
                }
            }
            rf::if_content_mob_goals! {
                #[::fabric::java_export(class = #mob_api, abi = "panama", name = "goal")]
                fn __rf_mob_goal(slot: i32, opcode: i32, id: i32, tick: i32, health: f32, data: i32, target: i64) -> i64 {
                    rf::mob_goal(slot, opcode, id, tick, health, data, target)
                }
            }
            rf::if_content_mobs! {
                #[::fabric::java_export(class = #mob_api, abi = "panama", name = "definitions")]
                fn __rf_mobs(out: &mut [u8]) -> i32 {
                    rf::content_mobs(out)
                }
                #[::fabric::java_export(class = #mob_api, abi = "panama", name = "create")]
                fn __rf_create_mob(slot: i32, id: i32) -> i64 {
                    rf::create_mob(slot, id)
                }
            }
            rf::if_content_custom_fluids! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "fluids")]
                fn __rf_custom_fluids(out: &mut [u8]) -> i32 {
                    rf::content_custom_fluids(out)
                }
            }
            rf::if_content_item_fluids! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "itemFluids")]
                fn __rf_item_fluids(out: &mut [u8]) -> i32 {
                    rf::content_item_fluids(out)
                }
            }
            rf::if_content_providers! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "providers")]
                fn __rf_providers(out: &mut [u8]) -> i32 {
                    rf::content_lookup::take(out)
                }
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "provider")]
                fn __rf_provider(slot: i32, entity_id: i32, x: i32, y: i32, z: i32, side: i32) -> i64 {
                    rf::content_lookup::invoke(slot, entity_id, x, y, z, side)
                }
            }
            rf::if_content_attachment_observe! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "attachmentChanged")]
                fn __rf_attached(slot: i32, msb: i64, lsb: i64, before: i64, after: i64) -> i32 {
                    rf::attachment_changed(slot, msb, lsb, before, after)
                }
            }
            rf::if_content_components! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "components")]
                fn __rf_components(out: &mut [u8]) -> i32 {
                    rf::content_components(out)
                }
            }
            rf::if_protocol_install! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "protocols")]
                fn __rf_protocols(out: &mut [u8]) -> i32 {
                    rf::content_protocols(out)
                }
            }
            rf::if_content_biome_features! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "biomeFeatures")]
                fn __rf_biome_features(out: &mut [u8]) -> i32 {
                    rf::content_biome_features(out)
                }
            }
            rf::if_content_attachments! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "attachments")]
                fn __rf_attachments(out: &mut [u8]) -> i32 {
                    rf::content_attachments(out)
                }
            }
            rf::if_content_registry_sync! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "registryListeners")]
                fn __rf_registry_listeners() -> i32 {
                    ::fabric::content::registry_sync::mask()
                }
            }
            rf::if_content_sync_add! {
                #[::fabric::java_export(class = #content_api, name = "entryAdded")]
                fn __rf_entry_added<'a>(
                    java: &mut ::fabric::java::Java<'_, 'a>,
                    kind: i32,
                    raw_id: i32,
                    id: String,
                    value: rf::JObject<'a>,
                ) -> ::fabric::Result<i32> {
                    ::fabric::content::registry_sync::added(java, kind, raw_id, &id, value)
                }
            }
            rf::if_content_sync_remap! {
                #[::fabric::java_export(class = #content_api, name = "onRemap")]
                fn __rf_on_remap<'a>(
                    java: &mut ::fabric::java::Java<'_, 'a>,
                    kind: i32,
                    state: rf::JObject<'a>,
                    changes: rf::JObject<'a>,
                ) -> ::fabric::Result<i32> {
                    ::fabric::content::registry_sync::remapped(java, kind, state, changes)
                }
            }
            rf::if_content_rules! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "rules")]
                fn __rf_rules(out: &mut [u8]) -> i32 {
                    rf::content_rules(out)
                }
            }
            rf::if_content_rule_change! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "ruleChanged")]
                fn __rf_rule_changed(slot: i32, value: i32) -> i32 {
                    rf::rule_changed(slot, value)
                }
            }
            rf::if_content_menus! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "menus")]
                fn __rf_menus(out: &mut [u8]) -> i32 {
                    rf::content_menus(out)
                }
            }
            rf::if_content_blocks! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "blocks")]
                fn __rf_blocks(out: &mut [u8]) -> i32 {
                    rf::content_blocks(out)
                }
            }
            rf::if_content_dynamic_path! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "landPath")]
                fn __rf_land_path(slot:i32, x:i32, y:i32, z:i32, min_y:i32, height:i32, flags:i32) -> i32 {
                    ::fabric::content::tables::land_path(slot,x,y,z,min_y,height,flags)
                }
            }
            rf::if_content_registry_tables! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "registryTables")]
                fn __rf_registry_tables(out:&mut [u8])->i32 {
                    ::fabric::content::tables::take(out)
                }
            }
            rf::if_content_creative_tabs! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "creativeTabs")]
                fn __rf_creative_tabs(out: &mut [u8]) -> i32 {
                    ::fabric::content::creative::take(out)
                }
            }
            rf::if_content_items! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "items")]
                fn __rf_items(out: &mut [u8]) -> i32 {
                    rf::content_items(out)
                }
            }
            rf::if_content_block_switch! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "switchBlock")]
                fn __rf_switch_block(slot: i32, x: i32, y: i32, z: i32, facing: i32, lit: i32) -> i32 {
                    rf::switch_block(slot, x, y, z, facing, lit)
                }
            }
            rf::if_content_block_tick! {
                #[::fabric::java_export(class = #content_api, abi = "panama", name = "tickBlock")]
                fn __rf_tick_block(slot: i32, x: i32, y: i32, z: i32, game_time: i64, data: i32) -> i64 {
                    rf::tick_block(slot, x, y, z, game_time, data)
                }
            }
            rf::if_content_block_use! {
                #[::fabric::java_export(class = #content_api, name = "useBlock")]
                fn __rf_use_block<'a>(
                    java: &mut ::fabric::java::Java<'_, 'a>,
                    slot: i32,
                    player: rf::JObject<'a>,
                    level: rf::JObject<'a>,
                    position: rf::JObject<'a>,
                ) -> ::fabric::Result<i32> {
                    rf::use_block(java, slot, player, level, position)
                }
            }
            rf::if_content_item_use! {
                #[::fabric::java_export(class = #content_api, name = "useItem")]
                fn __rf_use_item<'a>(
                    java: &mut ::fabric::java::Java<'_, 'a>,
                    slot: i32,
                    player: rf::JObject<'a>,
                    level: rf::JObject<'a>,
                    hand: i32,
                ) -> ::fabric::Result<i32> {
                    rf::use_item(java, slot, player, level, hand)
                }
            }
            rf::if_client_keys! {
                #[::fabric::java_export(class = #client_api, abi = "panama", name = "keys")]
                fn __rf_keys(out: &mut [u8]) -> i32 {
                    rf::client_keys::definitions(out)
                }
            }
            rf::if_client_options! {
                #[::fabric::java_export(class = #client_api, abi = "panama", name = "options")]
                fn __rf_options(out: &mut [u8]) -> i32 {
                    rf::client_ui::options(out)
                }
                #[::fabric::java_export(class = #client_api, abi = "panama", name = "apply")]
                fn __rf_apply(values: &[i32]) -> i32 {
                    rf::client_ui::apply(values)
                }
            }
            rf::if_client_startup! {
                #[::fabric::java_export(class = #client_api, abi = "panama", name = "startup")]
                fn __rf_startup(out: &mut [u8]) -> i32 {
                    rf::client_ui::startup(out)
                }
                #[::fabric::java_export(class = #client_api, abi = "panama", name = "progress")]
                fn __rf_progress(vulkan: bool) -> i64 {
                    rf::client_ui::progress(vulkan)
                }
            }
            rf::if_client_sections! {
                #[::fabric::java_export(class = #client_api, abi = "panama", name = "sections")]
                fn __rf_sections() -> i32 {
                    rf::client_sections::settings()
                }
                #[::fabric::java_export(class = #client_api, abi = "panama", name = "publish",
                    segments = "publish")]
                fn __rf_publish(records: &[i32], palette: &[u8]) {
                    rf::client_sections::publish(records, palette);
                }
            }
            rf::if_vulkan! { rf::export_vulkan!(#vulkan); }
        };
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_attributes() {
        for bad in [
            quote! { id="1" },
            quote! { group="com..example" },
            quote! { entrypoints(client) },
            quote! { id="ok", id="other" },
            quote! { unknown="x" },
        ] {
            assert!(
                expand(
                    bad,
                    syn::parse_quote!(
                        struct Root;
                    )
                )
                .is_err()
            );
        }
    }
}
