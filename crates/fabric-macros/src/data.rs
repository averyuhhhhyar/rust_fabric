//! Data-only declarations. Parse the literal grammar here and validate game
//! semantics in the packager, which also handles foreign-target libraries.
mod ingredients;

use crate::assets::encode;
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::BTreeMap;
use syn::{
    Error, Ident, LitChar, LitFloat, LitInt, LitStr, Token, braced, bracketed, parse::ParseStream,
};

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

fn condition(input: ParseStream<'_>) -> syn::Result<String> {
    let op: Ident = input.parse()?;
    if !matches!(op.to_string().as_str(), "AllMods" | "AnyMods" | "NoMods") {
        return Err(Error::new(op.span(), "expected AllMods, AnyMods or NoMods"));
    }
    let list;
    syn::parenthesized!(list in input);
    let mods = list.parse_terminated(|line| line.parse::<LitStr>(), Token![,])?;
    if mods.is_empty() {
        return Err(list.error("missing mod IDs"));
    }
    let ids = mods.iter().map(LitStr::value).collect::<Vec<_>>();
    Ok(serde_json::to_string(&(op.to_string(), ids)).expect("condition"))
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
            ("item_tag" | "block_tag", "values") | ("recipe", "pattern") => strings(input)?,
            ("recipe" | "advancement", "when") => condition(input)?,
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
    } else if kind == "advancement" {
        if !fields.contains_key("criteria") {
            return Err(Error::new(id.span(), "missing advancement criteria"));
        }
    } else if !fields.contains_key("values") {
        return Err(Error::new(id.span(), "expected tag values"));
    }
    let record = encode(&id, kind, fields)?;
    Ok(quote!(::fabric::__private::package_data!(#record)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse::Parser;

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
