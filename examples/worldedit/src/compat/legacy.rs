// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decode the single selected legacy.json in file order. A platform override
//! replaces the default resource, including when entries fail to resolve.
//! Keep opaque keys intact: the JVM uses them for both exact string lookup and
//! the iteration order of its reverse HashMultimap.

use super::registry::Object;
use crate::extent::schematic::snbt::syntax;
use crate::util::string::close_utf16;
use serde::Deserialize;
use serde::de::{Error, MapAccess, Visitor};
use std::collections::HashSet;

const MAX_BYTES: usize = 8 << 20;
const MAX_ENTRIES: usize = 1 << 16;

#[derive(Deserialize)]
struct Resource {
    blocks: Rows,
    #[serde(default)]
    items: Rows,
}

#[derive(Default)]
struct Rows(Vec<(String, String)>);

impl<'de> Deserialize<'de> for Rows {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        struct Ordered;
        impl<'de> Visitor<'de> for Ordered {
            type Value = Rows;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("legacy keys mapped to registry names")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Rows, M::Error> {
                let mut keys = HashSet::new();
                let mut rows = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, String>()? {
                    if rows.len() == MAX_ENTRIES || !keys.insert(key.clone()) {
                        return Err(M::Error::custom("duplicate or oversized legacy mapping"));
                    }
                    rows.push((key, value));
                }
                Ok(Rows(rows))
            }
        }
        de.deserialize_map(Ordered)
    }
}

/// Two tables in order, each containing a count followed by pairs of
/// length-prefixed UTF-8 strings. All integers are big-endian. No partial writes.
#[fabric::java_export(class = "dev.rustfabric.worldedit.LegacyKeys", abi = "panama")]
fn decode(json: &[u8], output: &mut [u8]) -> i32 {
    if json.len() > MAX_BYTES {
        return -1;
    }
    let json = json.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(json);
    let Ok(Object(resource)) = serde_json::from_slice::<Object<Resource>>(json) else {
        return -1;
    };
    let tables = [resource.blocks.0, resource.items.0];
    let size = 8 + tables
        .iter()
        .flatten()
        .map(|(key, name)| 8 + key.len() + name.len())
        .sum::<usize>();
    if size > MAX_BYTES {
        return -1;
    }
    if size <= output.len() {
        let mut cursor = 0;
        let mut put = |bytes: &[u8]| {
            output[cursor..cursor + bytes.len()].copy_from_slice(bytes);
            cursor += bytes.len();
        };
        for rows in tables {
            put(&(rows.len() as u32).to_be_bytes());
            for (key, value) in rows {
                for text in [key, value] {
                    put(&(text.len() as u32).to_be_bytes());
                    put(text.as_bytes());
                }
            }
        }
    }
    size as i32
}

const OPEN: u16 = b'[' as u16;
const TAG: u16 = b'{' as u16;
const COMMA: u16 = b',' as u16;
const EQUAL: u16 = b'=' as u16;
fn extra(unit: u16) -> bool {
    unit == b';' as u16 || unit == b'|' as u16
}

/// A legacy block literal has no actor, legacy recursion or wildcard mode.
/// Return UTF-16 endpoints for type, optional tag and property assignments.
/// Shape errors in individual properties are recorded in sequence: the JVM
/// stops at the first unknown property and discards previous assignments.
#[fabric::java_export(class = "dev.rustfabric.worldedit.LegacyKeys", abi = "panama")]
fn literal(input: &[u16], spans: &mut [i32]) -> i32 {
    if input.is_empty() || input.len() > MAX_BYTES || spans.len() < 3 {
        return -1;
    }
    let name = input
        .iter()
        .position(|&c| c == OPEN || c == TAG || extra(c))
        .unwrap_or(input.len());
    if name == 0 {
        return -1;
    }
    let mut cursor = name;
    let mut used = 3;
    if input.get(cursor) == Some(&OPEN) {
        let Some(end) = close_utf16(&input[cursor..]) else {
            return -1;
        };
        let mut start = cursor + 1;
        cursor += end + 1;
        let mut fields = &input[start..cursor - 1];
        // String.split(",", 0) drops trailing empty fields, except on "".
        if fields.is_empty() {
            return -1;
        }
        while let Some(tail) = fields.strip_suffix(&[COMMA]) {
            fields = tail;
        }
        if !fields.is_empty() {
            for field in fields.split(|&c| c == COMMA) {
                let Some(target) = spans.get_mut(used..used + 4) else {
                    return -1;
                };
                let mut pair = field;
                while let Some(rest) = pair.strip_suffix(&[EQUAL]) {
                    pair = rest;
                }
                target.fill(-1);
                if let Some(i) = pair.iter().position(|&c| c == EQUAL)
                    && !pair[i + 1..].contains(&EQUAL)
                {
                    target.copy_from_slice(&[
                        start as i32,
                        (start + i) as i32,
                        (start + i + 1) as i32,
                        (start + pair.len()) as i32,
                    ]);
                }
                start += field.len() + 1;
                used += 4;
            }
        }
    }
    let tag = cursor;
    let mut valid_tag = true;
    if input.get(cursor) == Some(&TAG) {
        let Some((end, valid)) = syntax::bounds(&input[cursor..]) else {
            return -1;
        };
        cursor += end + 1;
        valid_tag = valid;
    }
    let rest = &input[cursor..];
    if rest.first().is_some_and(|&c| !extra(c))
        || (cursor != tag && !rest.iter().copied().all(extra))
    {
        return -1;
    }
    // A negative end defers a syntax error until after property lookup.
    let end = if valid_tag {
        cursor as i32
    } else {
        -(cursor as i32)
    };
    spans[..3].copy_from_slice(&[name as i32, tag as i32, end]);
    used as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_keys_preserve_order_and_duplicate_keys_fail() {
        let mut out = [7; 64];
        let data = br#"{"items":{},"blocks":{"9:0":"x","1:0":"y"}}"#;
        assert_eq!(decode(data, &mut out[..12]), 32);
        assert_eq!(decode(br#"{"blocks":{"a":"x","a":"y"}}"#, &mut out), -1);
        assert_eq!(decode(br#"{"items":{"x":"y"}}"#, &mut out), -1);
        assert_eq!(out, [7; 64]);
        assert_eq!(decode(data, &mut out), 32);
        assert_eq!(&out[..4], &2_i32.to_be_bytes());
        assert_eq!(&out[8..11], b"9:0");
        assert_eq!(&out[20..23], b"1:0");
        assert_eq!(&out[28..32], &0_i32.to_be_bytes());
        assert_eq!(out[32], 7);
    }

    #[test]
    fn reject_positional_resource_and_tables_without_partial_output() {
        let mut output = [0xa5; 128];
        for invalid in [
            br#"[{},{}]"#.as_slice(),
            br#"[{"1:0":"minecraft:stone"}]"#,
            br#"{"blocks":[],"items":{}}"#,
            br#"{"blocks":{},"items":[]}"#,
            br#"{"blocks":{},"blocks":{}}"#,
            br#"{"blocks":{"1:0":"good"},"items":{"2:0":false}}"#,
        ] {
            assert_eq!(decode(invalid, &mut output), -1);
            assert_eq!(output, [0xa5; 128]);
        }
        let valid = br#" {"items":{},"blocks":{},"extra":[1]}"#;
        assert_eq!(decode(valid, &mut output), 8);
        assert_eq!(output[..8], [0; 8]);
        assert_eq!(output[8], 0xa5);
    }

    #[test]
    fn property_spans_and_context_free_literals() {
        let mut spans = [0; 16];
        let utf16 = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        assert_eq!(literal(&utf16("x[a=v,b=z,]{id:'y'}"), &mut spans), 11);
        assert_eq!(&spans[..11], &[1, 11, 19, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(literal(&utf16("x[a=v,b]"), &mut spans), 11);
        assert_eq!(&spans[7..11], &[-1; 4]);
        assert_eq!(literal(&utf16("x{}"), &mut spans), 3);
        assert_eq!(&spans[..3], &[1, 1, -3]);
        assert_eq!(literal(&utf16("x{bad}"), &mut spans), 3);
        assert_eq!(&spans[..3], &[1, 1, -6]);
        assert_eq!(literal(&utf16("x;meta"), &mut spans), 3);
        for invalid in ["", "x[", "x[]", "x[a=b][c=d]", "x{}|meta", "x{", "x{}tail"] {
            assert_eq!(literal(&utf16(invalid), &mut spans), -1, "{invalid}");
        }
    }
}
