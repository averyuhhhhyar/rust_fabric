//! Keep the original [operator, arguments] representation for simple mod tests.
use serde_json::Value;
use syn::{Error, Ident, LitStr, Token, parenthesized, parse::ParseStream};

pub(super) fn parse(input: ParseStream<'_>) -> syn::Result<String> {
    Ok(predicate(input, 1, &mut 64, false)?.to_string())
}

pub(super) fn overlay(input: ParseStream<'_>) -> syn::Result<Value> {
    predicate(input, 1, &mut 64, true)
}

fn predicate(
    input: ParseStream<'_>,
    level: u8,
    remaining: &mut u8,
    mods_only: bool,
) -> syn::Result<Value> {
    if level > 8 || *remaining == 0 {
        return Err(input.error("resource condition exceeds eight levels or 64 predicates"));
    }
    *remaining -= 1;
    let op: Ident = input.parse()?;
    let name = op.to_string();
    let args;
    parenthesized!(args in input);
    let nested = match name.as_str() {
        "All" | "Any" | "Not" => true,
        "AllMods" | "AnyMods" | "NoMods" => false,
        "RegistryContains" | "TagsExist" | "FeaturesEnabled" if !mods_only => false,
        _ => return Err(Error::new(op.span(), "unknown resource condition")),
    };
    let mut values = Vec::new();
    while !args.is_empty() {
        values.push(if nested {
            predicate(&args, level + 1, remaining, mods_only)?
        } else {
            Value::String(args.parse::<LitStr>()?.value())
        });
        if !args.is_empty() {
            args.parse::<Token![,]>()?;
        }
    }
    let valid = match name.as_str() {
        "Not" => 1..=1,
        "RegistryContains" | "TagsExist" => 2..=65,
        _ => 1..=64,
    };
    if !valid.contains(&values.len()) {
        return Err(Error::new(
            op.span(),
            format!("invalid argument count for {name}, expected {valid:?}"),
        ));
    }
    Ok(Value::Array(vec![
        Value::String(name),
        Value::Array(values),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse::Parser;

    #[test]
    fn preserve_leaf_records_and_validate_tree_shape() {
        assert_eq!(
            parse.parse_str(r#"NoMods("absent",)"#).unwrap(),
            r#"["NoMods",["absent"]]"#
        );
        let leaf = r#"AllMods("amber")"#;
        let compound = r#"All(Any(Not(NoMods("amber")),TagsExist("minecraft:item","amber:gems")),RegistryContains("minecraft:block","minecraft:stone"), FeaturesEnabled("minecraft:vanilla"),)"#;
        assert!(parse.parse_str(compound).is_ok());
        for bad in [
            "All()",
            "Not()",
            "Any(item)",
            r#"Not("item")"#,
            r#"Not(AllMods("first"),NoMods("second"))"#,
            r#"RegistryContains("minecraft:block")"#,
            "TagsExist()",
            "FeaturesEnabled(value)",
            "Any(Unknown())",
            r#"NoMods("first" "second")"#,
        ] {
            assert!(parse.parse_str(bad).is_err(), "{bad}");
        }
        let depth = |n| format!("{}{leaf}{}", "Not(".repeat(n), ")".repeat(n));
        let width = |n| format!("Any({})", vec![leaf; n].join(","));
        assert!(parse.parse_str(&depth(7)).is_ok());
        assert!(parse.parse_str(&depth(8)).is_err());
        assert!(parse.parse_str(&width(63)).is_ok());
        assert!(parse.parse_str(&width(64)).is_err());
    }
}
