//! Select one vanilla pool. Its random draws always run in Minecraft.
use proc_macro2::TokenStream;
use syn::{Error, Ident, LitInt, LitStr, Token, bracketed, parenthesized, parse::ParseStream};

type Count = (u8, u8);

pub fn table(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    super::declaration(input, "loot_table")
}

fn count(input: ParseStream<'_>, limit: u8) -> syn::Result<Count> {
    let first: LitInt = input.parse()?;
    let min = first.base10_parse()?;
    let max = if input.parse::<Option<Token![..=]>>()?.is_some() {
        input.parse::<LitInt>()?.base10_parse()?
    } else {
        min
    };
    if min == 0 || max < min || max > limit {
        return Err(Error::new(
            first.span(),
            format!("expected a value or inclusive range in 1..={limit}"),
        ));
    }
    Ok((min, max))
}

pub(super) fn rolls(input: ParseStream<'_>) -> syn::Result<String> {
    Ok(serde_json::to_string(&count(input, 64)?).expect("rolls"))
}

fn entry(input: ParseStream<'_>) -> syn::Result<(Option<String>, u16, Count)> {
    let kind: Ident = input.parse()?;
    let args;
    parenthesized!(args in input);
    let item = match kind.to_string().as_str() {
        "Item" => {
            let id = args.parse::<LitStr>()?.value();
            if !args.is_empty() {
                args.parse::<Token![,]>()?;
            }
            Some(id)
        }
        "Empty" => None,
        _ => return Err(Error::new(kind.span(), "expected Item or Empty")),
    };
    let mut weight = None;
    let mut amount = None;
    while !args.is_empty() {
        let key: Ident = args.parse()?;
        args.parse::<Token![=]>()?;
        match key.to_string().as_str() {
            "count" if item.is_some() && amount.is_none() => amount = Some(count(&args, 99)?),
            "weight" if weight.is_none() => {
                let value = args.parse::<LitInt>()?.base10_parse::<u16>()?;
                if value == 0 {
                    return Err(Error::new(key.span(), "expected positive weight"));
                }
                weight = Some(value);
            }
            _ => {
                return Err(Error::new(
                    key.span(),
                    "unexpected or duplicate loot option",
                ));
            }
        }
        if !args.is_empty() {
            args.parse::<Token![,]>()?;
        }
    }
    Ok((item, weight.unwrap_or(1), amount.unwrap_or((1, 1))))
}

pub(super) fn entries(input: ParseStream<'_>) -> syn::Result<String> {
    let list;
    bracketed!(list in input);
    let entries = list
        .parse_terminated(entry, Token![,])?
        .into_iter()
        .collect::<Vec<_>>();
    if !(1..=64).contains(&entries.len()) {
        return Err(list.error("expected 1..=64 loot entries"));
    }
    Ok(serde_json::to_string(&entries).expect("loot entries"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse::Parser;

    #[test]
    fn deterministic_loot_grammar() {
        let a=table.parse_str(r#""a:reward",context=Chest,rolls=1..=4,entries=[Item("a:amber",weight=2,count=1..=3),Empty()]"#).unwrap();
        let b=table.parse_str(r#""a:reward",entries=[Item("a:amber",count=1..=3,weight=2),Empty(weight=1),],rolls=1..=4,context=Chest"#).unwrap();
        assert_eq!(a.to_string(), b.to_string());
        for invalid in [
            r#"context=Player,entries=[Empty()]"#,
            "entries=[Empty()]",
            "context=Chest",
            "context=Empty,entries=[]",
            "context=Chest,rolls=2..=1,entries=[Empty()]",
            "context=Chest,entries=[Empty(count=1)]",
            "context=Empty,entries=[Empty(weight=0)]",
            r#"context=Chest,entries=[Item("a:x",count=1..4)]"#,
            r#"context=Empty,entries=[Item("a:x",weight=1,weight=2)]"#,
            r#"context=Empty,entries=[Item("a:x",count=100)]"#,
        ] {
            assert!(
                table
                    .parse_str(&format!(r#""a:reward",{invalid}"#))
                    .is_err(),
                "{invalid}"
            );
        }
    }
}
