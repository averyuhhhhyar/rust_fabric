//! Data-only declarations. Parse the literal grammar here and validate game
//! semantics in the packager, which also handles foreign-target libraries.
use crate::assets::encode;
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::BTreeMap;
use syn::{
    Error, Ident, LitChar, LitFloat, LitInt, LitStr, Token, braced, bracketed, parse::ParseStream,
};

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
        let ingredient = entries.parse::<LitStr>()?.value();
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
            ("item_tag" | "block_tag", "values") | ("recipe", "pattern" | "ingredients") => {
                strings(input)?
            }
            ("recipe", "key") => symbols(input)?,
            ("recipe", "count" | "cooking_time") => {
                input.parse::<LitInt>()?.base10_parse::<u32>()?.to_string()
            }
            ("recipe", "experience") => input
                .parse::<LitFloat>()?
                .base10_parse::<f32>()?
                .to_string(),
            ("recipe", "result" | "smelting" | "stonecutting" | "unlock") => {
                input.parse::<LitStr>()?.value()
            }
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
