// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checked mixed-radix indices for canonical block states and bounded, call-local
//! decoding of platform registry resources. The JVM owns all plugin objects.

use crate::world::registry::legacy_from_block;
use serde::Deserialize;
use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use std::marker::PhantomData;

#[fabric::java_export(class = "dev.rustfabric.worldedit.StateLayout", abi = "panama")]
fn extend(stride: i32, count: i32) -> i32 {
    if stride <= 0 || count <= 0 {
        return -1;
    }
    stride.checked_mul(count).unwrap_or(-1)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.StateLayout", abi = "panama")]
fn replace(index: i32, stride: i32, previous: i32, next: i32) -> i32 {
    if index < 0 || stride <= 0 || previous < 0 || next < 0 || previous > index / stride {
        return -1;
    }
    (next - previous)
        .checked_mul(stride)
        .and_then(|delta| index.checked_add(delta))
        .unwrap_or(-1)
}

fn properties(state: &str) -> (&str, &str) {
    state
        .strip_suffix(']')
        .and_then(|s| s.split_once('['))
        .unwrap_or((state, ""))
}

/// Reverse lookup against the existing verified historical table. Newer
/// properties may be absent from its entries. Ambiguous matches stay unknown.
#[fabric::java_export(class = "dev.rustfabric.worldedit.StateLayout", abi = "panama")]
fn legacy(state: &[u8]) -> i32 {
    let Ok(state) = std::str::from_utf8(state) else {
        return 0;
    };
    let (name, values) = properties(state);
    let found = legacy_from_block::<()>(name, |candidate| {
        let (_, required) = properties(candidate);
        Ok(required.is_empty()
            || required
                .split(',')
                .all(|pair| values.split(',').any(|live| live == pair)))
    });
    match found {
        Ok(Some((id, data))) => (id << 4) | data,
        _ => 0,
    }
}

const MAX_BYTES: usize = 8 << 20;

/// Derived struct decoders also accept positional arrays. The registry schema
/// requires named JSON objects. Forward only maps, without buffering a JSON tree.
#[derive(Default)]
pub(super) struct Object<T>(pub(super) T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        struct Fields<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Fields<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a registry object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        de.deserialize_map(Fields(PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    localized_name: String,
    #[serde(default)]
    max_stack_size: i32,
    #[serde(default)]
    max_damage: i32,
    #[serde(default)]
    material: Object<Material>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Material {
    is_air: bool,
    full_cube: bool,
    opaque: bool,
    power_source: bool,
    liquid: bool,
    solid: bool,
    fragile_when_pushed: bool,
    unpushable: bool,
    ticks_randomly: bool,
    movement_blocker: bool,
    burnable: bool,
    tool_required: bool,
    replaced_during_placement: bool,
    is_translucent: bool,
    has_container: bool,
    light_value: i32,
    hardness: f32,
    resistance: f32,
    slipperiness: f32,
}

impl Material {
    fn flags(&self) -> u32 {
        [
            self.is_air,
            self.full_cube,
            self.opaque,
            self.power_source,
            self.liquid,
            self.solid,
            self.fragile_when_pushed,
            self.unpushable,
            self.ticks_randomly,
            self.movement_blocker,
            self.burnable,
            self.tool_required,
            self.replaced_during_placement,
            self.is_translucent,
            self.has_container,
        ]
        .into_iter()
        .rev()
        .fold(0, |bits, flag| (bits << 1) | u32::from(flag))
    }
}

/// Length-prefixed UTF-8 id and label, then big-endian material words read by
/// BundledRegistries. A short buffer returns the exact size and stays untouched.
#[fabric::java_export(class = "dev.rustfabric.worldedit.StateLayout", abi = "panama")]
fn bundled(json: &[u8], output: &mut [u8], blocks: bool) -> i32 {
    if json.len() > MAX_BYTES {
        return -1;
    }
    let Ok(entries) = serde_json::from_slice::<Vec<Object<Entry>>>(json) else {
        return -1;
    };
    // Strings are bounded by the original JSON length. Each entry must
    // contain two named string fields, bounding the fixed overhead too.
    let fixed = if blocks { 28 } else { 16 };
    let size = entries
        .iter()
        .map(|Object(e)| fixed + e.id.len() + e.localized_name.len())
        .sum::<usize>();
    if size > MAX_BYTES {
        return -1;
    }
    if size > output.len() {
        return size as i32;
    }
    let mut offset = 0;
    let mut write = |bytes: &[u8]| {
        output[offset..offset + bytes.len()].copy_from_slice(bytes);
        offset += bytes.len();
    };
    for Object(entry) in entries {
        for text in [entry.id, entry.localized_name] {
            write(&(text.len() as u32).to_be_bytes());
            write(text.as_bytes());
        }
        if blocks {
            let Object(m) = entry.material;
            write(&m.flags().to_be_bytes());
            write(&m.light_value.to_be_bytes());
            write(&m.hardness.to_be_bytes());
            write(&m.resistance.to_be_bytes());
            write(&m.slipperiness.to_be_bytes());
        } else {
            write(&entry.max_stack_size.to_be_bytes());
            write(&entry.max_damage.to_be_bytes());
        }
    }
    offset as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_slots_and_bad_inputs() {
        assert_eq!(extend(extend(1, 2), 3), 6);
        assert_eq!(extend(i32::MAX, 2), -1);
        assert_eq!(extend(2, 0), -1);
        for i in 0..6 {
            for digit in 0..3 {
                assert_eq!(replace(i, 2, i / 2, digit), i % 2 + digit * 2);
            }
        }
        assert_eq!(replace(1, 1, 0, i32::MAX), -1);
        assert_eq!(replace(0, 1, 1, 0), -1);
        assert_eq!(replace(0, 1, 0, -1), -1);
        assert_eq!(legacy(b"minecraft:oak_log[axis=x]"), (17 << 4) | 4);
        assert_eq!(legacy(b"minecraft:water[extra=true,level=0]"), 8 << 4);
        assert_eq!(legacy(b"example:missing"), 0);
    }

    #[test]
    fn platform_records_are_atomic_and_big_endian() {
        let record = br#"[{"id":"x","localizedName":"a","maxStackSize":64,"material":{"isAir":true,"solid":true,"hardness":0.5}}]"#;
        let mut bytes = [0xff; 32];
        assert_eq!(bundled(record, &mut bytes[..16], true), 30);
        assert_eq!(bundled(b"[{}", &mut bytes, false), -1);
        assert_eq!(bytes, [0xff; 32]);
        assert_eq!(bundled(record, &mut bytes, true), 30);
        assert_eq!(
            &bytes[..14],
            &[0, 0, 0, 1, b'x', 0, 0, 0, 1, b'a', 0, 0, 0, 33]
        );
        assert_eq!(&bytes[18..22], &0.5_f32.to_be_bytes());
        assert_eq!(&bytes[30..], &[0xff; 2]);
        assert_eq!(bundled(record, &mut bytes, false), 18);
        assert_eq!(&bytes[10..18], &[0, 0, 0, 64, 0, 0, 0, 0]);
    }

    #[test]
    fn require_named_registry_fields_before_publishing() {
        let mut output = [0xa5; 128];
        for invalid in [
            br#"[["x","a"]]"#.as_slice(),
            br#"[{"id":"x","localizedName":"a","material":[]}]"#,
            br#"[{"id":"x","localizedName":"a","material":[true]}]"#,
            br#"[{"id":"x","localizedName":"a"},["y","b"]]"#,
            br#"[{"id":"x","id":"y","localizedName":"a"}]"#,
        ] {
            for blocks in [true, false] {
                assert_eq!(bundled(invalid, &mut output, blocks), -1);
                assert_eq!(output, [0xa5; 128]);
            }
        }
        let valid = br#"[{"material":{},"localizedName":"a","id":"x","future":[1]}]"#;
        assert_eq!(bundled(valid, &mut output, true), 30);
        assert_eq!(bundled(valid, &mut output, false), 18);
    }

    #[test]
    fn reject_invalid_types_and_oversized_input_without_publishing() {
        let mut output = [0xa5; 128];
        for invalid in [
            br#"[{"id":"x","localizedName":2}]"#.as_slice(),
            br#"[{"localizedName":"missing id"}]"#,
            br#"[{"id":"x","localizedName":"a","material":{"solid":"false"}}]"#,
            br#"[{"id":"x","localizedName":"a","maxDamage":2147483648}]"#,
            br#"[{"id":"x","localizedName":"a"},{"id":null}]"#,
        ] {
            assert_eq!(bundled(invalid, &mut output, true), -1);
        }
        let mut padded = vec![b' '; MAX_BYTES + 1];
        padded[..2].copy_from_slice(b"[]");
        assert_eq!(bundled(&padded[..MAX_BYTES], &mut output, false), 0);
        assert_eq!(bundled(&padded, &mut output, false), -1);
        assert_eq!(output, [0xa5; 128]);
    }
}
