//! Data-only declarations. Parse the literal grammar here and validate game
//! semantics in the packager, which also handles foreign-target libraries.
mod conditions;
mod ingredients;
pub(super) mod loot;
pub(super) mod overlays;

use crate::assets::encode;
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::BTreeMap;
use syn::{
    Error, Ident, LitChar, LitFloat, LitInt, LitStr, Token, braced, bracketed, parse::ParseStream,
};

pub fn builtin_pack(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    let id: LitStr = input.parse()?;
    input.parse::<Token![,]>()?;
    let activation: Ident = input.parse()?;
    let mode = match activation.to_string().as_str() {
        "Optional" => "NORMAL",
        "DefaultEnabled" => "DEFAULT_ENABLED",
        "AlwaysEnabled" => "ALWAYS_ENABLED",
        _ => {
            return Err(Error::new(
                activation.span(),
                "expected Optional, DefaultEnabled or AlwaysEnabled",
            ));
        }
    };
    if !input.is_empty() {
        input.parse::<Token![,]>()?;
    }
    let record = encode(
        &id,
        "builtin_pack",
        BTreeMap::from([("activation".to_owned(), mode.to_owned())]),
    )?;
    Ok(quote!({
        if ::fabric::__private::CONTENT_BUILTIN_PACKS {
            ::fabric::__private::package_data!(#record);
        } else {
            let _ =
                ::fabric::__private::omitted::<()>("__rustfabric_use_v2[content.builtin_packs]__");
        }
    }))
}

pub fn flat_dimension(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    declaration(input, "flat_dimension")
}

fn layers(input: ParseStream<'_>) -> syn::Result<String> {
    let entries;
    bracketed!(entries in input);
    if entries.is_empty() {
        return Err(entries.error("expected at least one dimension layer"));
    }
    let mut layers = Vec::new();
    let mut height = 0;
    while !entries.is_empty() {
        let pair;
        syn::parenthesized!(pair in entries);
        let count: LitInt = pair.parse()?;
        let amount = count.base10_parse::<u16>()?;
        height += u32::from(amount);
        if amount == 0 || height > 384 {
            return Err(Error::new(
                count.span(),
                "expected positive layers totaling at most 384 blocks",
            ));
        }
        pair.parse::<Token![,]>()?;
        let block: LitStr = pair.parse()?;
        if !pair.is_empty() {
            return Err(pair.error("expected (height, block)"));
        }
        layers.push((amount, block.value()));
        if !entries.is_empty() {
            entries.parse::<Token![,]>()?;
        }
    }
    Ok(serde_json::to_string(&layers).expect("dimension layers"))
}

pub fn surface_scatter(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    declaration(input, "surface_scatter")
}

pub fn ore(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    declaration(input, "ore")
}

fn vertical_range(input: ParseStream<'_>) -> syn::Result<String> {
    fn anchor(input: ParseStream<'_>) -> syn::Result<i32> {
        let negative = input.parse::<Option<Token![-]>>()?.is_some();
        let literal: LitInt = input.parse()?;
        let value = literal.base10_parse::<i32>()?;
        if value < 0 {
            return Err(Error::new(literal.span(), "unexpected second sign"));
        }
        Ok(if negative { -value } else { value })
    }
    let bottom = anchor(input)?;
    input.parse::<Token![..=]>()?;
    let top = anchor(input)?;
    if bottom > top {
        return Err(input.error("ore height range is inverted"));
    }
    Ok(format!("{bottom}..={top}"))
}

pub fn advancement(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    declaration(input, "advancement")
}

fn criteria(input: ParseStream<'_>) -> syn::Result<String> {
    let entries;
    braced!(entries in input);
    let mut triggers = BTreeMap::new();
    while !entries.is_empty() {
        let name: Ident = entries.parse()?;
        entries.parse::<Token![:]>()?;
        let kind: Ident = entries.parse()?;
        let target = match kind.to_string().as_str() {
            "HasItem" | "Consumes" | "Places" | "Kills" | "EntersDimension" | "Unlocks" => {
                let args;
                syn::parenthesized!(args in entries);
                let id: LitStr = args.parse()?;
                if !args.is_empty() {
                    return Err(args.error("expected a single resource ID"));
                }
                Some(id.value())
            }
            "Tick" | "Impossible" => None,
            _ => return Err(Error::new(kind.span(), "unknown advancement trigger")),
        };
        if triggers
            .insert(name.to_string(), (kind.to_string(), target))
            .is_some()
        {
            return Err(Error::new(name.span(), "duplicate criterion"));
        }
        if !entries.is_empty() {
            entries.parse::<Token![,]>()?;
        }
    }
    if triggers.is_empty() {
        return Err(entries.error("expected at least one criterion"));
    }
    Ok(serde_json::to_string(&triggers.into_iter().collect::<Vec<_>>()).expect("criteria"))
}

fn requirements(input: ParseStream<'_>) -> syn::Result<String> {
    let list;
    bracketed!(list in input);
    let mut groups = Vec::new();
    while !list.is_empty() {
        let group;
        bracketed!(group in list);
        let names = group.parse_terminated(|line| line.parse::<Ident>(), Token![,])?;
        if names.is_empty() {
            return Err(group.error("empty requirement group"));
        }
        groups.push(names.iter().map(Ident::to_string).collect::<Vec<_>>());
        if !list.is_empty() {
            list.parse::<Token![,]>()?;
        }
    }
    if groups.is_empty() {
        return Err(list.error("expected at least one requirement group"));
    }
    Ok(serde_json::to_string(&groups).expect("requirements"))
}

pub fn item_tag(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    declaration(input, "item_tag")
}

pub fn block_tag(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    declaration(input, "block_tag")
}

pub fn recipe(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    declaration(input, "recipe")
}

fn strings(input: ParseStream<'_>) -> syn::Result<String> {
    let list;
    bracketed!(list in input);
    let values = list.parse_terminated(|line| line.parse::<LitStr>(), Token![,])?;
    if values.is_empty() {
        return Err(list.error("expected at least one literal"));
    }
    Ok(
        serde_json::to_string(&values.iter().map(LitStr::value).collect::<Vec<_>>())
            .expect("string literals"),
    )
}

fn symbols(input: ParseStream<'_>) -> syn::Result<String> {
    let entries;
    braced!(entries in input);
    let mut key = BTreeMap::new();
    while !entries.is_empty() {
        let symbol = entries.parse::<LitChar>()?;
        entries.parse::<Token![=>]>()?;
        let ingredient = ingredients::one(&entries)?;
        if key.insert(symbol.value(), ingredient).is_some() {
            return Err(Error::new(symbol.span(), "duplicate recipe symbol"));
        }
        if !entries.is_empty() {
            entries.parse::<Token![,]>()?;
        }
    }
    Ok(serde_json::to_string(&key.into_iter().collect::<Vec<_>>()).expect("symbol pairs"))
}

fn declaration(input: ParseStream<'_>, kind: &str) -> syn::Result<TokenStream> {
    let id: LitStr = input.parse()?;
    let mut fields = BTreeMap::new();
    while !input.is_empty() {
        input.parse::<Token![,]>()?;
        if input.is_empty() {
            break;
        }
        let field: Ident = input.parse()?;
        input.parse::<Token![=]>()?;
        let name = field.to_string();
        let value = match (kind, name.as_str()) {
            ("surface_scatter", "block" | "on") => input.parse::<LitStr>()?.value(),
            ("ore", "height") => vertical_range(input)?,
            ("surface_scatter", "attempts") | ("ore", "size" | "attempts") => {
                input.parse::<LitInt>()?.base10_parse::<u16>()?.to_string()
            }
            ("ore", "discard_air") => {
                if input.peek(LitFloat) {
                    input
                        .parse::<LitFloat>()?
                        .base10_parse::<f32>()?
                        .to_string()
                } else {
                    input.parse::<LitInt>()?.base10_parse::<u16>()?.to_string()
                }
            }
            ("ore", "block" | "replaces") => input.parse::<LitStr>()?.value(),
            ("flat_dimension", "layers") => layers(input)?,
            ("flat_dimension", "biome") => input.parse::<LitStr>()?.value(),
            ("flat_dimension", "features") => input.parse::<syn::LitBool>()?.value.to_string(),
            ("item_tag" | "block_tag", "values") | ("recipe", "pattern") => strings(input)?,
            ("loot_table", "context") => {
                let kind: Ident = input.parse()?;
                if kind != "Chest" && kind != "Empty" {
                    return Err(Error::new(kind.span(), "expected Chest or Empty"));
                }
                kind.to_string()
            }
            ("loot_table", "rolls") => loot::rolls(input)?,
            ("loot_table", "entries") => loot::entries(input)?,
            ("recipe" | "advancement" | "loot_table", "when") => conditions::parse(input)?,
            ("advancement", "criteria") => criteria(input)?,
            ("advancement", "requirements") => requirements(input)?,
            ("advancement", "recipes") => strings(input)?,
            ("advancement", "experience") => {
                input.parse::<LitInt>()?.base10_parse::<i32>()?.to_string()
            }
            (
                "advancement",
                "icon" | "title" | "description" | "background" | "parent" | "title_key"
                | "description_key",
            ) => input.parse::<LitStr>()?.value(),
            ("advancement", "toast" | "announce" | "hidden") => {
                input.parse::<syn::LitBool>()?.value.to_string()
            }
            ("advancement", "frame") => {
                let frame: Ident = input.parse()?;
                match frame.to_string().as_str() {
                    "Task" | "Goal" | "Challenge" => frame.to_string().to_ascii_lowercase(),
                    _ => return Err(Error::new(frame.span(), "expected Task, Goal or Challenge")),
                }
            }
            ("recipe", "key") => symbols(input)?,
            ("recipe", "count" | "cooking_time") => {
                input.parse::<LitInt>()?.base10_parse::<u32>()?.to_string()
            }
            ("recipe", "experience") => input
                .parse::<LitFloat>()?
                .base10_parse::<f32>()?
                .to_string(),
            ("recipe", "ingredients") => ingredients::list(input)?,
            ("recipe", "smelting" | "stonecutting") => ingredients::single(input)?,
            ("recipe", "result" | "unlock") => input.parse::<LitStr>()?.value(),
            _ => {
                return Err(Error::new(
                    field.span(),
                    format!("unknown {kind} field {name}"),
                ));
            }
        };
        if fields.insert(name.clone(), value).is_some() {
            return Err(Error::new(
                field.span(),
                format!("duplicate {kind} field {name}"),
            ));
        }
    }
    if kind == "recipe" {
        let modes = ["pattern", "ingredients", "smelting", "stonecutting"];
        if !fields.contains_key("result")
            || modes.iter().filter(|&&k| fields.contains_key(k)).count() != 1
        {
            return Err(Error::new(
                id.span(),
                "expected result and one of pattern, ingredients, smelting or stonecutting",
            ));
        }
        if fields.contains_key("pattern") != fields.contains_key("key") {
            return Err(Error::new(
                id.span(),
                "shaped recipes require both pattern and key",
            ));
        }
        if !fields.contains_key("smelting")
            && (fields.contains_key("experience") || fields.contains_key("cooking_time"))
        {
            return Err(Error::new(
                id.span(),
                "experience and cooking_time require smelting",
            ));
        }
    } else if kind == "surface_scatter" {
        for key in ["block", "on", "attempts"] {
            if !fields.contains_key(key) {
                return Err(Error::new(
                    id.span(),
                    format!("missing surface scatter {key}"),
                ));
            }
        }
    } else if kind == "ore" {
        for key in ["block", "replaces", "size", "attempts", "height"] {
            if !fields.contains_key(key) {
                return Err(Error::new(id.span(), format!("missing ore {key}")));
            }
        }
    } else if kind == "flat_dimension" {
        if !fields.contains_key("biome") || !fields.contains_key("layers") {
            return Err(Error::new(id.span(), "expected a biome and layers"));
        }
    } else if kind == "loot_table" {
        if !fields.contains_key("context") || !fields.contains_key("entries") {
            return Err(Error::new(id.span(), "expected a loot context and entries"));
        }
    } else if kind == "advancement" {
        if !fields.contains_key("criteria") {
            return Err(Error::new(id.span(), "missing advancement criteria"));
        }
    } else if !fields.contains_key("values") {
        return Err(Error::new(id.span(), "expected tag values"));
    }
    let record = encode(&id, kind, fields)?;
    if matches!(kind, "ore" | "surface_scatter") {
        return Ok(quote!({
            ::fabric::__private::package_data!(#record);
            ::fabric::content::PlacedFeatureKey::parse(#id)
        }));
    }
    if kind == "flat_dimension" {
        return Ok(quote!({
            ::fabric::__private::package_data!(#record);
            ::fabric::content::DimensionKey::parse(#id)
        }));
    }
    Ok(quote!(::fabric::__private::package_data!(#record)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse::Parser;

    #[test]
    fn builtin_packs_require_a_literal_and_known_activation() {
        assert!(
            builtin_pack
                .parse_str(r#""amber:extra",DefaultEnabled,"#)
                .is_ok()
        );
        for bad in [
            r#""amber:extra""#,
            r#""amber:extra",Default"#,
            r#"name,Optional"#,
            r#""amber:extra",AlwaysEnabled,Optional"#,
        ] {
            assert!(builtin_pack.parse_str(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn flat_dimensions_keep_bottom_to_top_order_and_validate_height() {
        let first = flat_dimension.parse_str(r#""amber:quarry",biome="minecraft:plains",layers=[(1,"a:b"),(383,"a:c"),],features=false"#).unwrap();
        let reordered = flat_dimension.parse_str(r#""amber:quarry",features=false,layers=[(1,"a:b"),(383,"a:c")],biome="minecraft:plains","#).unwrap();
        assert_eq!(first.to_string(), reordered.to_string());
        let reversed = flat_dimension.parse_str(r#""amber:quarry",biome="minecraft:plains",layers=[(383,"a:c"),(1,"a:b")],features=false"#).unwrap();
        assert_ne!(first.to_string(), reversed.to_string());
        for bad in [
            r#""a:q",layers=[(1,"a:b")]"#,
            r#""a:q",biome="a:b",layers=[]"#,
            r#""a:q",biome="a:b",layers=[(0,"a:b")]"#,
            r#""a:q",biome="a:b",layers=[(1,"a:b"),(384,"a:c")]"#,
            r#""a:q",biome="a:b",layers=[(1,"a:b",3)]"#,
            r#""a:q",biome="a:b",layers=[(1,"a:b")],features=1"#,
            r#""a:q",biome="a:b",layers=[(1,"a:b")],type="a:c""#,
        ] {
            assert!(flat_dimension.parse_str(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn surface_scatter_requires_substrate_and_attempts() {
        let parse = |s: &str| {
            surface_scatter.parse_str(&format!(r#""a:flowers",block="minecraft:dandelion",{s}"#))
        };
        assert!(parse(r##"on="#a:soil",attempts=3"##).is_ok());
        for bad in [
            "attempts=1",
            r#"on="a:b""#,
            r#"on="a:b",height=0..=99,attempts=2"#,
            r#"on="a:b",attempts=1.5"#,
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ore_heights_are_inclusive_and_preserve_sign() {
        let parse = |range: &str| {
            ore.parse_str(&format!(r#""a:ore",block="a:crystal",replaces="minecraft:stone",size=3,attempts=1,height={range}"#))
        };
        assert!(parse("-63..=-63").is_ok());
        assert!(parse("-63..=64").is_ok());
        for bad in [
            "0..1",
            "-1..=-2",
            "min..=max",
            "1.5..=8",
            "0..=32,height=0..=32",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn typed_criteria_and_load_conditions() {
        let a=advancement.parse_str(r#""m:a",criteria={a:Tick,b:HasItem("m:i")},requirements=[[a,b]],when=AllMods("example")"#).unwrap();
        let b=advancement.parse_str(r#""m:a",when=AllMods("example",),criteria={b:HasItem("m:i"),a:Tick,},requirements=[[a,b,],]"#).unwrap();
        assert_eq!(a.to_string(), b.to_string());
        for invalid in [
            "criteria = {}",
            "criteria={a:Tick,a:Impossible}",
            "criteria={a:Kills(entity)}",
            "criteria={a:Invalid}",
            "criteria={a:Tick()}",
            "criteria={a:Tick},requirements=[[]]",
            "criteria={a:Tick},when=AnyMods()",
            "criteria={a:Tick},when=AllMods(input)",
            "criteria={a:Tick},frame=Rare",
            "criteria={a:Tick},hidden=1",
            r#"title="Bad""#,
        ] {
            assert!(
                advancement
                    .parse_str(&format!(r#""m:a",{invalid}"#))
                    .is_err(),
                "{invalid}"
            );
        }
    }

    #[test]
    fn recipe_literals_have_canonical_keys() {
        let a = recipe
            .parse_str(r#""m:r", result="m:x", key={'Y'=>"m:b",'X'=>"m:a"}, pattern=["XY"]"#)
            .unwrap();
        let b = recipe
            .parse_str(r#""m:r", pattern=["XY",], result="m:x", key={'X'=>"m:a",'Y'=>"m:b",},"#)
            .unwrap();
        assert_eq!(a.to_string(), b.to_string());
        assert!(item_tag.parse_str(r#""m:t", values=["m:x"]"#).is_ok());
        assert!(block_tag.parse_str(r#""m:t", values=[input]"#).is_err());
        assert!(item_tag.parse_str(r#""m:t", values=[]"#).is_err());
        assert!(item_tag.parse_str(r#""m:t", result="m:x""#).is_err());
    }

    #[test]
    fn reject_mixed_and_incomplete_recipe_forms() {
        for fields in [
            r#"ingredients=["m:a"], ingredients=["m:b"]"#,
            r#"ingredients=["m:a"], smelting="m:x""#,
            r#"pattern=["A"]"#,
            r#"pattern=["A"], key={'A'=>"m:a",'A'=>"m:b"}"#,
            r#"stonecutting="m:x", cooking_time=20"#,
            r#"smelting="m:x", experience=value"#,
            r#"ingredients=["m:a"], count=-1"#,
            r#"type="special""#,
        ] {
            assert!(
                recipe
                    .parse_str(&format!(r#""m:r", result="m:b", {fields}"#))
                    .is_err(),
                "{fields}"
            );
        }
    }
}
