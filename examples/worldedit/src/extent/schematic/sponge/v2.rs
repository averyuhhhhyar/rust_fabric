// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! SpongeSchematicV2Writer. The root is named, Offset is absolute,
//! and the legacy WEOffset fields locate the origin relative to it.
use super::{ByteArray, Compound, Point, Result, Schematic, Value, invalid, varint, vector};

pub(super) fn difference(a: Point, b: Point) -> Result<Point> {
    Ok(Point::new(
        a.x.checked_sub(b.x).ok_or_else(invalid)?,
        a.y.checked_sub(b.y).ok_or_else(invalid)?,
        a.z.checked_sub(b.z).ok_or_else(invalid)?,
    ))
}

fn metadata(delta: Point) -> Value {
    const ID: &str = "rustfabric:fabric";
    let version = Value::String(env!("CARGO_PKG_VERSION").into());
    let platform = Compound::from([
        ("Name".into(), Value::String("Fabric-Rust".into())),
        ("Version".into(), version.clone()),
    ]);
    let platforms = Compound::from([(ID.into(), Value::Compound(platform))]);
    let editor = Compound::from([
        ("Version".into(), version),
        ("EditingPlatform".into(), Value::String(ID.into())),
        ("Offset".into(), vector(delta)),
        ("Platforms".into(), Value::Compound(platforms)),
    ]);
    Value::Compound(Compound::from([
        ("WEOffsetX".into(), Value::Int(delta.x)),
        ("WEOffsetY".into(), Value::Int(delta.y)),
        ("WEOffsetZ".into(), Value::Int(delta.z)),
        ("WorldEdit".into(), Value::Compound(editor)),
    ]))
}

pub(super) fn populate(s: &Schematic, root: &mut Compound, mut blocks: Compound) -> Result<()> {
    let min = s.region.min();
    root.insert("Offset".into(), vector(min));
    root.insert("Metadata".into(), metadata(difference(min, s.origin)?));
    root.insert("PaletteMax".into(), Value::Int(s.palette.len() as i32));
    root.insert(
        "BlockData".into(),
        blocks.remove("Data").ok_or_else(invalid)?,
    );
    root.extend(blocks);

    if let Some(volume) = &s.biomes {
        // V2 visits the lowest layer only. Palette order follows the first
        // occurrence in that layer, even after a clipboard transform.
        let area = s.cells.len() / s.region.size().y as usize;
        let mut palette = Compound::new();
        let mut data = Vec::with_capacity(area);
        for &cell in &volume.cells[..area] {
            let name = volume.palette.get(cell as usize).ok_or_else(invalid)?.key();
            let index = match palette.get(name) {
                Some(Value::Int(i)) => *i,
                _ => {
                    if palette.len() >= super::PALETTE_LIMIT {
                        return Err(invalid());
                    }
                    let index = palette.len() as i32;
                    palette.insert(name.to_owned(), Value::Int(index));
                    index
                }
            };
            varint(&mut data, index as u32);
        }
        root.insert("BiomePaletteMax".into(), Value::Int(palette.len() as i32));
        root.insert("BiomePalette".into(), Value::Compound(palette));
        root.insert("BiomeData".into(), Value::ByteArray(ByteArray::new(data)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Biome, GzDecoder, Sponge, nbt, read, write};
    use super::*;
    use crate::{extent::biomes::BiomeVolume, regions::CuboidRegion};
    use std::{io::Read, sync::Arc};

    fn sample() -> Schematic {
        let data = Compound::from([
            ("id".into(), Value::String("minecraft:chest".into())),
            ("x".into(), Value::Int(-3)),
            ("y".into(), Value::Int(64)),
            ("z".into(), Value::Int(8)),
            ("Data".into(), Value::String("flat payload".into())),
        ]);
        Schematic {
            region: CuboidRegion::new(Point::new(-4, 64, 8), Point::new(-3, 65, 9)),
            origin: Point::new(-2, 63, 8),
            palette: vec!["minecraft:air".into(), "minecraft:chest".into()],
            cells: vec![0, 1, 0, 0, 0, 0, 0, 0],
            biomes: Some(Arc::new(BiomeVolume {
                palette: ["minecraft:ocean", "minecraft:plains", "minecraft:desert"]
                    .map(|name| Biome::from_key(name).unwrap())
                    .into(),
                cells: vec![2, 2, 1, 2, 0, 0, 0, 0],
            })),
            entities: [(1, Arc::from(fastnbt::to_bytes(&data).unwrap()))].into(),
            occupants: Vec::new(),
        }
    }

    #[test]
    fn named_root_absolute_minimum_local_tags_and_lowest_biome_layer() {
        let s = sample();
        let mut bytes = Vec::new();
        write(&s, Sponge::V2, &mut bytes).unwrap();
        let mut raw = Vec::new();
        GzDecoder::new(&*bytes).read_to_end(&mut raw).unwrap();
        assert!(raw.starts_with(b"\x0a\0\x09Schematic"));
        let tags: Compound = nbt::read(&raw).unwrap();
        assert_eq!(tags["Version"], Value::Int(2));
        assert_eq!(tags["PaletteMax"], Value::Int(2));
        assert_eq!(tags["Offset"], vector(s.region.min()));
        assert_eq!(tags["Metadata"], metadata(Point::new(-2, 1, 0)));
        let Value::List(rows) = &tags["BlockEntities"] else {
            panic!()
        };
        let Value::Compound(entity) = &rows[0] else {
            panic!()
        };
        assert_eq!(entity.len(), 3);
        assert_eq!(entity["Pos"], vector(Point::new(1, 0, 0)));
        assert_eq!(entity["Id"].as_str(), Some("minecraft:chest"));
        assert_eq!(entity["Data"].as_str(), Some("flat payload"));
        assert_eq!(tags["BiomePaletteMax"], Value::Int(2));
        assert_eq!(
            tags["BiomeData"],
            Value::ByteArray(ByteArray::new(vec![0, 0, 1, 0]))
        );
        let loaded = read(&*bytes).unwrap();
        assert_eq!(loaded.origin, s.origin);
        assert_eq!(loaded.region, s.region);
        assert_eq!(loaded.cells, s.cells);
        let b = loaded.biomes.unwrap();
        assert_eq!(b.palette[0].key(), "minecraft:desert");
        assert_eq!(b.palette[1].key(), "minecraft:plains");
        assert_eq!(b.cells, [0, 0, 1, 0].repeat(2));
    }

    #[test]
    fn reject_unrepresentable_offset_and_unresolved_column() {
        assert!(difference(Point::ZERO, Point::new(i32::MIN, 0, 0)).is_err());
        let mut s = sample();
        s.origin.x = i32::MAX;
        assert!(write(&s, Sponge::V2, Vec::new()).is_err());
        s.origin = Point::ZERO;
        Arc::make_mut(s.biomes.as_mut().unwrap()).cells[0] = 3;
        assert!(write(&s, Sponge::V2, Vec::new()).is_err());
    }
}
