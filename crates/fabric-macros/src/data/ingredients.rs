//! Leaves keep the existing resource-ID encoding. Only compound inputs
//! contain a tagged expression, with no user-provided raw JSON.
use serde_json::{Value, json};
use std::collections::BTreeMap;
use syn::{
    Error, Ident, LitBool, LitInt, LitStr, Token, bracketed, parenthesized, parse::ParseStream,
};

pub(super) fn list(input: ParseStream<'_>) -> syn::Result<String> {
    let list;
    bracketed!(list in input);
    let values = list.parse_terminated(one, Token![,])?;
    if !(1..=9).contains(&values.len()) {
        return Err(list.error("expected one to nine ingredients"));
    }
    Ok(Value::Array(values.into_iter().collect()).to_string())
}

pub(super) fn single(input: ParseStream<'_>) -> syn::Result<String> {
    Ok(match one(input)? {
        Value::String(id) => id,
        compound => compound.to_string(),
    })
}

pub(super) fn one(input: ParseStream<'_>) -> syn::Result<Value> {
    parse(input, 0, &mut 64)
}

fn parse(input: ParseStream<'_>, depth: u8, budget: &mut u8) -> syn::Result<Value> {
    if depth > 8 || *budget == 0 {
        return Err(input.error("ingredient exceeds eight levels or 64 terms"));
    }
    *budget -= 1;
    if input.peek(LitStr) {
        let id: LitStr = input.parse()?;
        if id.value().starts_with('[') {
            return Err(Error::new(id.span(), "expected a resource ID or tag"));
        }
        return Ok(Value::String(id.value()));
    }
    let operator: Ident = input.parse()?;
    let args;
    parenthesized!(args in input);
    let name = operator.to_string();
    if name == "Components" {
        let base = parse(&args, depth + 1, budget)?;
        let mut fields = BTreeMap::new();
        while !args.is_empty() {
            args.parse::<Token![,]>()?;
            if args.is_empty() {
                break;
            }
            let key: Ident = args.parse()?;
            args.parse::<Token![=]>()?;
            let value = match key.to_string().as_str() {
                "damage" | "max_damage" | "max_stack_size" => {
                    json!(args.parse::<LitInt>()?.base10_parse::<u32>()?)
                }
                "glint" => json!(args.parse::<LitBool>()?.value),
                _ => return Err(Error::new(key.span(), "unknown ingredient component")),
            };
            if fields.insert(key.to_string(), value).is_some() {
                return Err(Error::new(key.span(), "duplicate ingredient component"));
            }
        }
        if fields.is_empty() {
            return Err(args.error("missing ingredient components"));
        }
        return Ok(json!([name, base, fields.into_iter().collect::<Vec<_>>()]));
    }
    let mut terms = vec![Value::String(name.clone())];
    while !args.is_empty() {
        terms.push(parse(&args, depth + 1, budget)?);
        if !args.is_empty() {
            args.parse::<Token![,]>()?;
        }
    }
    let count = terms.len() - 1;
    match name.as_str() {
        "AnyOf" | "AllOf" if (2..=16).contains(&count) => Ok(Value::Array(terms)),
        "Except" if count == 2 => Ok(Value::Array(terms)),
        "AnyOf" | "AllOf" => Err(args.error("expected 2..=16 ingredients")),
        "Except" => Err(args.error("expected Except(base, excluded)")),
        _ => Err(Error::new(operator.span(), "unknown ingredient operator")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse::Parser;
    #[test]
    fn component_order_and_expression_bounds() {
        let a = single
            .parse_str(r#"Components("m:t",damage=2,glint=true)"#)
            .unwrap();
        let b = single
            .parse_str(r#"Components("m:t",glint=true,damage=2,)"#)
            .unwrap();
        assert_eq!(a, b);
        for s in [
            r#"AnyOf("m:b")"#,
            r#"AllOf(item, "m:a")"#,
            r#"Except("m:b","m:a","m:c")"#,
            r#"Components("m:x")"#,
            r#"Components("m:x",glint=2)"#,
            r#"Components("m:x",damage=1,damage=2)"#,
            r#"Components("m:x",nonsense=2)"#,
            r#""[false]""#,
        ] {
            assert!(single.parse_str(s).is_err(), "{s}");
        }
        let mut deep = r#""m:x""#.to_string();
        for _ in 0..8 {
            deep = format!(r#"AnyOf({deep},"m:y")"#);
        }
        assert!(single.parse_str(&deep).is_ok());
        assert!(
            single
                .parse_str(&format!(r#"AnyOf({deep},"m:y")"#))
                .is_err()
        );
    }
}
