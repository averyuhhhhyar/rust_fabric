// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ExtentEntityCopy's offset tags are block positions. Unlike the entity's
//! location, these transform around a block corner, without a half offset.
use super::block_transform::{direction, rotate_direction};
use crate::{
    Error, Result,
    math::{BlockVector3 as Point, transform::Transform},
};
use fastnbt::{IntArray, Value};
use std::{collections::HashMap, f64::consts::TAU, sync::Arc};

type Compound = HashMap<String, Value>;
const FACES: [&str; 6] = ["down", "up", "north", "south", "west", "east"];

pub(super) struct Placement {
    pub tag: Arc<[u8]>,
    pub tile: Option<[f64; 3]>,
}

// LinNumberTag.value().intValue() accepts every numeric NBT type,
// including legacy short and long coordinates.
fn integer(value: &Value) -> Option<i32> {
    Some(match value {
        Value::Byte(n) => i32::from(*n),
        Value::Short(n) => i32::from(*n),
        Value::Int(n) => *n,
        Value::Long(n) => *n as i32,
        Value::Float(n) => *n as i32,
        Value::Double(n) => *n as i32,
        _ => return None,
    })
}

fn coordinates(tag: &Compound, [x, y, z]: [&str; 3]) -> Option<[i32; 3]> {
    Some([
        integer(tag.get(x)?)?,
        integer(tag.get(y)?)?,
        integer(tag.get(z)?)?,
    ])
}

pub(super) fn transform_tag(
    raw: &Arc<[u8]>,
    from: Point,
    to: Point,
    transform: Transform,
    position: [f64; 3],
) -> Result<Placement> {
    // Skip allocation and decoding for snapshots without positional tags.
    if ![&b"block_pos"[..], b"home_pos", b"leash", b"TileX", b"Leash"]
        .iter()
        .any(|needle| raw.windows(needle.len()).any(|s| s == *needle))
    {
        return Ok(Placement {
            tag: Arc::clone(raw),
            tile: None,
        });
    }
    let malformed = || Error::message("Invalid clipboard entity data.");
    let mut nbt: Compound = fastnbt::from_bytes(raw).map_err(|_| malformed())?;
    let painting = matches!(nbt.get("id"),Some(Value::String(id)) if id=="minecraft:painting");
    let from = [from.x, from.y, from.z].map(f64::from);
    let to = [to.x, to.y, to.z].map(f64::from);
    let moved = |at: [i32; 3]| {
        let delta = transform.vector(std::array::from_fn(|i| f64::from(at[i]) - from[i]));
        std::array::from_fn::<_, 3, _>(|i| (delta[i] + to[i]).floor() as i32)
    };
    let mut changed = false;
    // The pinned Java reader takes X/Y/Z from the root, then writes those
    // coordinates back into the Leash compound.
    const XYZ: [&str; 3] = ["X", "Y", "Z"];
    if nbt.contains_key("Leash")
        && let Some(point) = coordinates(&nbt, XYZ)
        && let Some(Value::Compound(leash)) = nbt.get_mut("Leash")
    {
        for (key, n) in XYZ.into_iter().zip(moved(point)) {
            leash.insert(key.into(), Value::Int(n));
        }
        changed = true;
    }
    for key in ["leash", "home_pos"] {
        if let Some(Value::IntArray(value)) = nbt.get_mut(key)
            && let Ok(point) = <[i32; 3]>::try_from(&value[..])
        {
            // Four words denote a UUID, not a block anchor.
            *value = IntArray::new(moved(point).to_vec());
            changed = true;
        }
    }
    // When both formats are present, the clipboard pose and the emitted
    // tag deliberately have opposite preferences in ExtentEntityCopy.
    let modern = match nbt.get("block_pos") {
        Some(Value::IntArray(value)) => <[i32; 3]>::try_from(&value[..]).ok(),
        _ => None,
    };
    let legacy = coordinates(&nbt, ["TileX", "TileY", "TileZ"]);
    let tile = modern
        .or(legacy)
        .map(|point| point.map(f64::from))
        .filter(|at| painting || *at == position);
    if let Some(at) = legacy.or(modern) {
        nbt.insert(
            "block_pos".into(),
            Value::IntArray(IntArray::new(moved(at).to_vec())),
        );
        turn_frame(&mut nbt, painting, transform);
        changed = true;
    }
    let tag = if changed {
        fastnbt::to_bytes(&nbt).map_err(|_| malformed())?.into()
    } else {
        Arc::clone(raw)
    };
    Ok(Placement { tag, tile })
}

fn turn_frame(nbt: &mut Compound, painting: bool, transform: Transform) {
    let Some((key, index)) = ["Facing", "facing"]
        .into_iter()
        .find_map(|key| Some((key, integer(nbt.get(key)?)?)))
    else {
        return;
    };
    let faces: &[&str] = if painting {
        &["south", "west", "north", "east"]
    } else {
        &FACES
    };
    let Some(&old) = faces.get(index as usize) else {
        return;
    };
    let new = rotate_direction(transform, old, painting);
    let Some(next) = faces.iter().position(|&name| name == new) else {
        return;
    };
    nbt.insert(key.to_owned(), Value::Byte(next as i8));
    if painting || transform == Transform::default() {
        return;
    }
    let map = matches!(nbt.get("Item"),Some(Value::Compound(item)) if matches!(item.get("id"),Some(Value::String(id)) if id=="minecraft:filled_map"));
    if let Some(Value::Byte(rotation)) = nbt.get_mut("ItemRotation") {
        *rotation = turn_item(transform, old, new, *rotation, if map { 4 } else { 8 });
    }
}

fn cross([x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> [f64; 3] {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}
fn dot([x, y, z]: [f64; 3], [a, b, c]: [f64; 3]) -> f64 {
    x * a + y * b + z * c
}
fn base(face: &str) -> [f64; 3] {
    if matches!(face, "up" | "down") {
        [0., 0., -1.]
    } else {
        [0., 1., 0.]
    }
}
fn turn_item(transform: Transform, old: &str, new: &str, rotation: i8, count: i32) -> i8 {
    let target = transform.vector(rotation_vector(old, rotation, count));
    rotation_steps(new, target, count)
}

fn rotation_vector(old: &str, rotation: i8, count: i32) -> [f64; 3] {
    let step = TAU / f64::from(count);
    let (s, c) = (-f64::from(rotation) * step).sin_cos();
    let start = base(old);
    let normal = cross(direction(old).unwrap(), start);
    crate::util::direction::normalize(std::array::from_fn(|i| start[i] * c + normal[i] * s))
}

fn rotation_steps(new: &str, target: [f64; 3], count: i32) -> i8 {
    let step = TAU / f64::from(count);
    let up = base(new);
    let angle = dot(direction(new).unwrap(), cross(up, target)).atan2(dot(up, target));
    let shift = if new == "down" { count / 2 } else { 0 };
    (((-angle / step + 0.5).floor() as i32 + shift).rem_euclid(count)) as i8
}

// ExtentEntityCopy accepts arbitrary JVM transforms, including non-affine
// transforms. Apply the caller's actual callback between these two steps.
// The command path calls the same math directly without a JVM transition.
#[fabric::java_export(class = "dev.rustfabric.worldedit.EntityValues", abi = "panama")]
fn axis(face: i32, rotation: i32, map: bool, output: &mut [f64]) -> bool {
    let (Some(&old), Ok(rotation), [x, y, z]) =
        (FACES.get(face as usize), i8::try_from(rotation), output)
    else {
        return false;
    };
    [*x, *y, *z] = rotation_vector(old, rotation, if map { 4 } else { 8 });
    true
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.EntityValues")]
fn steps(face: i32, map: bool, x: f64, y: f64, z: f64) -> i32 {
    let Some(&new) = FACES.get(face as usize) else {
        return -1;
    };
    i32::from(rotation_steps(new, [x, y, z], if map { 4 } else { 8 }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn virtual_transforms_share_the_command_frame_math() {
        let transform = Transform::default().rotate(37., 12., 13.);
        for (i, old) in FACES.iter().enumerate() {
            let new = rotate_direction(transform, old, false);
            let j = FACES.iter().position(|face| *face == new).unwrap() as i32;
            for count in [4, 8] {
                for rotation in 0..count {
                    let mut v = [0.; 3];
                    assert!(axis(i as i32, rotation, count == 4, &mut v));
                    let [x, y, z] = transform.vector(v);
                    assert_eq!(
                        steps(j, count == 4, x, y, z),
                        i32::from(turn_item(transform, old, new, rotation as i8, count))
                    );
                }
            }
        }
        assert!(!axis(-1, 1, false, &mut [0.; 3]));
        assert!(!axis(0, 128, false, &mut [0.; 3]));
        assert!(!axis(0, 0, false, &mut [0.; 2]));
        assert_eq!(steps(6, false, 1., 2., 3.), -1);
    }

    #[test]
    fn legacy_hanging_anchors_convert_to_modern_positions_and_keep_other_fields() {
        let mut tags = Compound::from([
            ("id".into(), Value::String("minecraft:item_frame".into())),
            ("TileX".into(), Value::Double(1.75)),
            ("TileY".into(), Value::Long(-2)),
            ("TileZ".into(), Value::Short(3)),
            ("facing".into(), Value::Short(2)),
            ("X".into(), Value::Int(9)),
            ("Y".into(), Value::Int(4)),
            ("Z".into(), Value::Int(3)),
            (
                "Leash".into(),
                Value::Compound(Compound::from([("X".into(), Value::Int(3))])),
            ),
        ]);
        let apply = |data: &Compound, position| {
            transform_tag(
                &fastnbt::to_bytes(data).unwrap().into(),
                Point::ZERO,
                Point::new(11, -7, 13),
                Transform::default().rotate(90., 0., 0.),
                position,
            )
            .unwrap()
        };
        let placement = apply(&tags, [1., -2., 3.]);
        assert_eq!(placement.tile, Some([1., -2., 3.]));
        let mut both = tags.clone();
        both.insert(
            "block_pos".into(),
            Value::IntArray(IntArray::new(vec![7, 8, 9])),
        );
        let mixed = apply(&both, [7., 8., 9.]);
        assert_eq!(mixed.tile, Some([7., 8., 9.]));
        tags.insert(
            "block_pos".into(),
            Value::IntArray(IntArray::new(vec![8, -9, 14])),
        );
        tags.insert("facing".into(), Value::Byte(5));
        tags.insert(
            "Leash".into(),
            Value::Compound(Compound::from([
                ("X".into(), Value::Int(8)),
                ("Y".into(), Value::Int(-3)),
                ("Z".into(), Value::Int(22)),
            ])),
        );
        for result in [placement, mixed] {
            assert_eq!(fastnbt::from_bytes::<Compound>(&result.tag).unwrap(), tags);
        }
    }

    #[test]
    fn rotated_frames_turn_about_their_anchor_and_leash_uuids_do_not_move() {
        let mut tags = Compound::from([
            ("id".into(), Value::String("minecraft:item_frame".into())),
            (
                "block_pos".into(),
                Value::IntArray(IntArray::new(vec![1, 0, 0])),
            ),
            (
                "home_pos".into(),
                Value::IntArray(IntArray::new(vec![2, 1, 0])),
            ),
            (
                "leash".into(),
                Value::IntArray(IntArray::new(vec![3, 4, 5, 6])),
            ),
            ("Facing".into(), Value::Byte(2)),
            ("ItemRotation".into(), Value::Byte(1)),
        ]);
        let before = fastnbt::to_bytes(&tags).unwrap().into();
        let placed = transform_tag(
            &before,
            Point::ZERO,
            Point::EAST * 4,
            Transform::default().rotate(90., 0., 0.),
            [1., 0., 0.],
        )
        .unwrap();
        assert_eq!(placed.tile, Some([1., 0., 0.]));
        tags.insert(
            "block_pos".into(),
            Value::IntArray(IntArray::new(vec![4, 0, 1])),
        );
        tags.insert(
            "home_pos".into(),
            Value::IntArray(IntArray::new(vec![4, 1, 2])),
        );
        tags.insert("Facing".into(), Value::Byte(5));
        assert_eq!(fastnbt::from_bytes::<Compound>(&placed.tag).unwrap(), tags);
    }
}
