// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! TreePlanter shares the captured feature path; FloatingTreeRemover first
//! proves the whole connected tree is unsupported, then applies the edit.
use super::{Call, Point, Result};
use crate::{
    Error,
    command::{feature, layers::forest, region::order},
    function::Noise,
};
use fabric::{java::Java, server::blocks::StateId};
use std::collections::{HashMap, HashSet};

pub(super) fn tree(call: &mut Call, name: &str) -> Result<String> {
    let keys = forest::tree_keys(call.source)?;
    feature::lookup(&keys, name)
        .map(str::to_string)
        .ok_or_else(|| {
            Error::bad_value(
                "[type]",
                format!("Not a valid tree type: {name}"),
                "any tree type",
            )
        })
}

pub(super) fn plant(call: &mut Call, at: Point, key: &str) -> Result<bool> {
    let keys = forest::tree_keys(call.source)?;
    let trees = forest::Trees::new(key, &keys);
    let position = call.pos;
    let mut planted = false;
    let result = call.edit(|edit| {
        planted = trees.generate(edit, at, position, &mut Noise::new(), None)?;
        Ok(())
    });
    match result {
        Ok(_) if !planted => Err(Error::message("A tree can't go there.")),
        Ok(_) => Ok(true),
        Err(Error::ChangeLimit(_)) => Err(Error::message("Max blocks change limit reached.")),
        Err(error) => Err(error),
    }
}

#[fabric::java_method(class = "dev.rustfabric.worldedit.TreeBlocks", name = "kind")]
fn kind(java: &mut Java, state: i32) -> fabric::Result<i32> {}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Kind {
    Empty,
    Leaf,
    Wood,
    Other,
}
impl Kind {
    fn tree(self) -> bool {
        matches!(self, Self::Leaf | Self::Wood)
    }
}

const RANGE_SQUARED: i32 = 100 * 100;

fn directions() -> [Point; 6] {
    [
        -Point::SOUTH,
        Point::EAST,
        Point::SOUTH,
        -Point::EAST,
        Point::UP,
        -Point::UP,
    ]
}

// Public worlds may compute a block differently on each read. Publish the
// geometry once so they can run callbacks in the same order without a
// native crossing for every neighbor.
#[fabric::java_export(class = "dev.rustfabric.worldedit.TreeWalk", abi = "panama")]
fn layout(steps: &mut [i32]) -> i32 {
    if steps.len() != 18 {
        return 0;
    }
    for (output, point) in steps.as_chunks_mut::<3>().0.iter_mut().zip(directions()) {
        *output = [point.x, point.y, point.z];
    }
    RANGE_SQUARED
}

// One row per newly visited neighbor. A wall touching a leaf or vine
// does not support the tree; a wall touching a trunk or mushroom does.
fn connected<S>(
    origin: Point,
    source: &mut S,
    mut read: impl FnMut(&mut S, &[[i32; 3]], &mut [i32]) -> Result<()>,
    mut classify: impl FnMut(&mut S, i32) -> Result<Kind>,
) -> Result<(Vec<Point>, HashMap<Point, StateId>)> {
    let mut visited = HashSet::from([origin]);
    let mut encounter = vec![origin];
    let mut trees = HashMap::new();
    let mut frontier = vec![([origin.x, origin.y, origin.z], false)];
    let mut next = Vec::new();
    let mut kinds = HashMap::new();
    let mut states = Vec::new();
    let mut coords = Vec::new();
    while !frontier.is_empty() {
        next.clear();
        for chunk in frontier.chunks(4096) {
            coords.clear();
            coords.extend(chunk.iter().map(|(point, _)| *point));
            states.resize(coords.len(), -1);
            read(source, &coords, &mut states)?;
            for (&([x, y, z], from_wood), &raw) in chunk.iter().zip(&states) {
                let point = Point::new(x, y, z);
                let Some(id) = StateId::from_raw(raw) else {
                    continue;
                };
                let kind = match kinds.entry(raw) {
                    std::collections::hash_map::Entry::Occupied(e) => *e.get(),
                    std::collections::hash_map::Entry::Vacant(e) => {
                        *e.insert(classify(source, raw)?)
                    }
                };
                if !kind.tree() {
                    if point == origin {
                        return Err(Error::message("That's not a tree."));
                    }
                    if from_wood && kind == Kind::Other {
                        return Err(Error::message("That's not a floating tree."));
                    }
                    continue;
                }
                trees.insert(point, id);
                for d in directions() {
                    let n = point + d;
                    if (n - origin).squared_length() <= f64::from(RANGE_SQUARED)
                        && visited.insert(n)
                    {
                        encounter.push(n);
                        next.push(([n.x, n.y, n.z], kind == Kind::Wood));
                    }
                }
            }
        }
        std::mem::swap(&mut frontier, &mut next);
    }
    Ok((encounter, trees))
}

pub(super) fn remove(call: &mut Call, at: Point) -> Result<bool> {
    let (mut points, trees) = connected(
        at,
        call.source,
        |source, coords, states| Ok(source.snapshot_points_into(coords, states)?),
        |source, raw| {
            Ok(match source.with_java(|java| kind(java, raw))? {
                0 => Kind::Empty,
                1 => Kind::Leaf,
                2 => Kind::Wood,
                _ => Kind::Other,
            })
        },
    )?;
    // The upstream HashSet includes the surrounding air and snow too,
    // and their presence can change the first writes under a low limit.
    order::visit(call.source, &mut points)?;
    let air = call.block("air")?;
    match call.edit(|edit| {
        for point in points {
            if let Some(&before) = trees.get(&point) {
                edit.set_known(point, air, Some(before))?;
            }
        }
        Ok(())
    }) {
        Ok(_) => Ok(true),
        Err(Error::ChangeLimit(_)) => Err(Error::message("Max blocks change limit reached.")),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_world_layout_has_the_same_first_encounters() {
        let mut data = [9; 18];
        assert_eq!(layout(&mut data[..17]), 0);
        assert_eq!(data, [9; 18]);
        assert_eq!(layout(&mut data), 10_000);
        assert_eq!(
            data,
            [0, 0, -1, 1, 0, 0, 0, 0, 1, -1, 0, 0, 0, 1, 0, 0, -1, 0]
        );
    }

    #[test]
    fn leaves_can_border_a_wall_but_logs_must_not_touch_it() {
        let collect = |east| {
            connected(
                Point::ZERO,
                &mut (),
                |_, coords, states| {
                    for (&p, state) in coords.iter().zip(states) {
                        *state = match p {
                            [0, 0, 0] => 2,
                            [1, 0, 0] => east,
                            [2, 0, 0] => 3,
                            _ => 0,
                        };
                    }
                    Ok(())
                },
                |_, value| {
                    Ok(match value {
                        0 => Kind::Empty,
                        1 => Kind::Leaf,
                        2 => Kind::Wood,
                        _ => Kind::Other,
                    })
                },
            )
        };
        let (visited, trees) = collect(1).unwrap();
        assert_eq!(visited.len(), 12);
        assert_eq!(trees.len(), 2);
        assert!(
            matches!(collect(2),Err(Error::User(message)) if message=="That's not a floating tree.")
        );
    }
}
