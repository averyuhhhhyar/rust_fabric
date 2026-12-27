//! The macro emits a concrete trait query. The compiler resolves the impls,
//! even when they live outside the module that declares the mod.
mod hooks;
use heck::ToKebabCase;
use proc_macro::TokenStream;
use proc_macro2::{Literal, TokenStream as Tokens};
use quote::quote;
use std::collections::BTreeMap;
use syn::{Error, ItemStruct, LitStr, parse::Parser};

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
    "Bind a Java method, field or constructor with a typed Rust signature."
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
                rf::initialize(&ENTRIES, kind)
            }

            // SAFETY: the Java and Rust signatures both derive from the same
            // selected event layout. Empty mods export no JNI method.
            rf::export_dispatch!(rf, #dispatch);
            rf::if_server_play! {
                // SAFETY: the package verifier checks this per-mod JNI descriptor.
                // EnvUnowned translates errors and panics to Java exceptions.
                #[unsafe(export_name = #play)]
                pub extern "system" fn play<'local>(
                    mut env: rf::EnvUnowned<'local>,
                    class: rf::JClass<'local>,
                    context: rf::JObject<'local>,
                    slot: i32,
                    token: i64,
                    data: rf::jni::objects::JByteArray<'local>,
                ) {
                    env.with_env(|env| rf::dispatch_play(env, class, context, slot, token, data))
                        .resolve::<rf::jni::errors::ThrowRuntimeExAndDefault>()
                }
            }
            rf::if_commands! {
                // SAFETY: per-mod symbol and descriptor are checked at packaging.
                // EnvUnowned translates panics and errors to Java exceptions.
                #[unsafe(export_name = #command)]
                pub extern "system" fn command<'local>(
                    mut env: rf::EnvUnowned<'local>,
                    class: rf::JClass<'local>,
                    context: rf::JObject<'local>,
                    action: i32,
                    literal: rf::jni::objects::JString<'local>,
                    args: rf::jni::objects::JString<'local>,
                ) -> i32 {
                    env.with_env(|env| rf::dispatch_command(env, class, context, action, literal, args))
                        .resolve::<rf::jni::errors::ThrowRuntimeExAndDefault>()
                }
            }
            // Compile these adapters only when the linked mod uses the
            // corresponding API. The regular export macro owns both ABIs.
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
