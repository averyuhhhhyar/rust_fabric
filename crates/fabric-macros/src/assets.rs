//! Resource literals live only in code retained by the linker. They never
//! participate in binding discovery or force an otherwise unused adapter.
use data_encoding::BASE64_NOPAD;
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::BTreeMap;
use syn::{Ident, LitStr, Token, parse::ParseStream};

pub fn item(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    let (id, record) = record(input, "item")?;
    Ok(quote!({
        ::fabric::__private::if_content_items! { ::core::hint::black_box(#record); }
        ::fabric::content::ItemKey::parse(#id)
    }))
}

pub fn block(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    let (id, record) = record(input, "block")?;
    Ok(quote!({
        ::fabric::__private::if_content_blocks! { ::core::hint::black_box(#record); }
        ::fabric::content::BlockKey::parse(#id)
    }))
}

pub fn mob(input: ParseStream<'_>) -> syn::Result<TokenStream> {
    let (id, record) = record(input, "entity")?;
    Ok(quote!({
        ::fabric::__private::if_content_mobs! { ::core::hint::black_box(#record); }
        ::fabric::content::mob::MobKey::parse(#id)
    }))
}

fn record(input: ParseStream<'_>, kind: &str) -> syn::Result<(LitStr, String)> {
    let id: LitStr = input.parse()?;
    let mut fields = BTreeMap::new();
    while !input.is_empty() {
        input.parse::<Token![,]>()?;
        if input.is_empty() {
            break;
        }
        let field: Ident = input.parse()?;
        input.parse::<Token![=]>()?;
        let value = if kind == "block" && (field == "item" || field == "silk_touch") {
            input.parse::<syn::LitBool>()?.value.to_string()
        } else if kind == "block" && field == "drop_count" {
            input
                .parse::<syn::LitInt>()?
                .base10_parse::<u8>()?
                .to_string()
        } else {
            input.parse::<LitStr>()?.value()
        };
        if fields.insert(field.to_string(), value).is_some() {
            return Err(syn::Error::new(
                field.span(),
                format!("duplicate asset option {field}"),
            ));
        }
    }
    if kind == "block"
        && !fields.contains_key("drop")
        && (fields.contains_key("drop_count") || fields.contains_key("silk_touch"))
    {
        return Err(syn::Error::new(
            id.span(),
            "drop_count and silk_touch require drop",
        ));
    }
    if fields.keys().all(|name| name == "item") {
        return Err(syn::Error::new(
            id.span(),
            "expected a model, texture or translation",
        ));
    }
    let encoded = encode(&id, kind, fields)?;
    Ok((id, encoded))
}

pub(super) fn encode(
    id: &LitStr,
    kind: &str,
    fields: BTreeMap<String, String>,
) -> syn::Result<String> {
    let fields = fields.into_iter().collect::<Vec<_>>();
    let record = serde_json::to_vec(&(kind, id.value(), fields)).expect("asset strings");
    // Base64 keeps values opaque to the existing usage-marker scanner.
    let data = BASE64_NOPAD.encode(&record);
    if data.len() > 65536 {
        return Err(syn::Error::new(
            id.span(),
            "content asset record exceeds 64 KiB",
        ));
    }
    Ok(format!("__rustfabric_asset_v1[{data}]__"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse::Parser;

    #[test]
    fn block_item_is_an_explicit_boolean() {
        assert!(
            block
                .parse_str(r#""m:cube", texture="m:block/cube", item=true"#)
                .is_ok()
        );
        assert!(
            block
                .parse_str(r#""m:cube", model="m:block/cube", item="yes""#)
                .is_err()
        );
        assert!(block.parse_str(r#""m:cube", item=true"#).is_err());
        assert!(item.parse_str(r#""m:cube", item=true"#).is_err());
    }

    #[test]
    fn drops_take_typed_options() {
        assert!(block.parse_str(r#""m:q", drop = "self""#).is_ok());
        assert!(
            block
                .parse_str(r#""m:q", drop = "m:i", drop_count=2, silk_touch=true"#)
                .is_ok()
        );
        for invalid in [
            r#""m:q", drop_count=2"#,
            r#""m:q", silk_touch=false"#,
            r#""m:q", drop="m:i", drop_count="2""#,
            r#""m:q", drop="m:i", silk_touch="true""#,
        ] {
            assert!(block.parse_str(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn canonical_literals() {
        let a = item
            .parse_str(r#""m:cup", en_us="Cup", fr_fr="Tasse""#)
            .unwrap();
        let b = item
            .parse_str(r#""m:cup", fr_fr="Tasse", en_us="Cup","#)
            .unwrap();
        assert_eq!(a.to_string(), b.to_string());
        assert!(
            item.parse_str(r#""m:cup", en_us="Cup", en_us="Duplicate""#)
                .is_err()
        );
        assert!(mob.parse_str(r#""m:cat", en_us=value"#).is_err());
        assert!(mob.parse_str(r#""m:cat""#).is_err());
    }
}
