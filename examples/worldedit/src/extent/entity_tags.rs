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

pub(super) struct Placement {
    pub tag: Arc<[u8]>,
    pub tile: Option<[f64; 3]>,
}

pub(super) fn transform_tag(
    raw: &Arc<[u8]>,
    from: Point,
    to: Point,
    transform: Transform,
    position: [f64; 3],
) -> Result<Placement> {
    // Skip allocation and decoding for snapshots without positional tags.
    if ![&b"block_pos"[..], b"home_pos", b"leash"]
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
    let mut tile = None;
    let mut changed = false;
    for key in ["leash", "home_pos", "block_pos"] {
        let Some(Value::IntArray(value)) = nbt.get_mut(key) else {
            continue;
        };
        // Four words denote a UUID, not a block anchor.
        if value.len() != 3 {
            continue;
        }
        let at = [value[0], value[1], value[2]].map(f64::from);
        let from = [from.x, from.y, from.z].map(f64::from);
        let to = [to.x, to.y, to.z].map(f64::from);
        let moved = transform.vector(std::array::from_fn(|i| at[i] - from[i]));
        *value = IntArray::new((0..3).map(|i| (moved[i] + to[i]).floor() as i32).collect());
        changed = true;
        if key == "block_pos" {
            if painting || at == position {
                tile = Some(at);
            }
            turn_frame(&mut nbt, painting, transform);
        }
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
        .find_map(|key| match nbt.get(key) {
            Some(Value::Byte(n)) => Some((key, i32::from(*n))),
            Some(Value::Int(n)) => Some((key, *n)),
            _ => None,
        })
    else {
        return;
    };
    let faces: &[&str] = if painting {
        &["south", "west", "north", "east"]
    } else {
        &["down", "up", "north", "south", "west", "east"]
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
    let step = TAU / f64::from(count);
    let (s, c) = (-f64::from(rotation) * step).sin_cos();
    let start = base(old);
    let normal = cross(direction(old).unwrap(), start);
    let target = transform.vector(std::array::from_fn(|i| start[i] * c + normal[i] * s));
    let up = base(new);
    let angle = dot(direction(new).unwrap(), cross(up, target)).atan2(dot(up, target));
    let shift = if new == "down" { count / 2 } else { 0 };
    (((-angle / step + 0.5).floor() as i32 + shift).rem_euclid(count)) as i8
}

#[cfg(test)]
mod tests {
    use super::*;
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
