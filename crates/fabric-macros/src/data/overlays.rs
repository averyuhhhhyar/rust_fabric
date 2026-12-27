//! A single ordered metadata declaration per mod, independent of linker order.
use super::conditions;
use crate::assets::encode;
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::{BTreeMap, BTreeSet};
use syn::{Error, LitStr, Token, parse::ParseStream};

pub fn parse(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    let owner: LitStr = input.parse()?;
    let id = LitStr::new(&format!("{}:overlays", owner.value()), owner.span());
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();
    while !input.is_empty() {
        input.parse::<Token![,]>()?;
        if input.is_empty() {
            break;
        }
        let directory: LitStr = input.parse()?;
        let name = directory.value();
        if !seen.insert(name.clone()) || seen.len() > 64 {
            return Err(Error::new(
                directory.span(),
                "expected up to 64 distinct overlay directories",
            ));
        }
        input.parse::<Token![=>]>()?;
        entries.push((name, conditions::overlay(input)?));
    }
    if entries.is_empty() {
        return Err(input.error("expected an overlay directory and condition"));
    }
    let options = BTreeMap::from([(
        "entries".into(),
        serde_json::to_string(&entries).expect("overlay entries"),
    )]);
    let record = encode(&id, "pack_overlays", options)?;
    Ok(quote!(::fabric::__private::package_data!(#record)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse::Parser;

    #[test]
    fn no_registry_or_feature_set_during_pack_selection() {
        let good = r#""amber","first"=>All(AnyMods("mod_a"),Not(NoMods("amber"))),"second"=>AnyMods("mod_b"),"#;
        assert!(parse.parse_str(good).is_ok());
        for bad in [
            r#""amber","#,
            r#""amber","on"=>AllMods("abc"),"on"=>NoMods("abc")"#,
            r#""amber","on"=>Not(Any(RegistryContains("minecraft:block","minecraft:stone")))"#,
            r#""amber","on"=>TagsExist("minecraft:item","amber:tag")"#,
            r#""amber","on"=>FeaturesEnabled("minecraft:vanilla")"#,
        ] {
            assert!(parse.parse_str(bad).is_err(), "{bad}");
        }
    }
}
