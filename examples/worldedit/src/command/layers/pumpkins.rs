// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GardenPatchGenerator follows one randomly branching vine at a time.
//! Its reads include earlier admitted writes, even inside one JNI batch.
use super::{
    Arguments, Call, CuboidRegion, Noise, Point, Result, StateId, Terrain, classify, edit_session,
};
use crate::edit_session::EditSession;

struct Garden {
    region: CuboidRegion,
    states: Vec<StateId>,
    terrain: Vec<Terrain>,
    leaves: StateId,
    log: StateId,
    plant: StateId,
    noise: Noise,
}

const REACH: i32 = 4;

fn starts() -> [Point; 4] {
    [Point::SOUTH, -Point::SOUTH, Point::EAST, -Point::EAST]
}

fn in_range(base: Point, p: Point) -> bool {
    let offset = p - base;
    offset.x * offset.x + offset.y * offset.y + offset.z * offset.z <= REACH * REACH
}

fn offsets(direction: u8, height: i32) -> [Point; 3] {
    let (x, z, log_x, log_z, fruit_x, fruit_z) = match direction {
        0 => (1, 0, 1, -1, 0, -1),
        1 => (0, 1, 1, 0, 1, 1),
        2 => (0, -1, -1, 0, -1, 1),
        _ => (-1, 0, -1, -1, -1, -1),
    };
    [
        Point::new(x, 0, z),
        Point::new(log_x, height, log_z),
        Point::new(fruit_x, 0, fruit_z),
    ]
}

/// Export the four starting offsets and every possible (step, log, fruit)
/// branch once per JVM class loader. Live pattern calls can change subsequent
/// reads, so a plugin cannot safely precompute a whole patch of edits.
#[fabric::java_export(class = "dev.rustfabric.worldedit.GardenRows", abi = "panama")]
fn layout(rows: &mut [i32]) -> i32 {
    const WORDS: usize = (4 + 4 * 3 * 3) * 3;
    if rows.len() != WORDS {
        return 0;
    }
    let branches =
        (0..4).flat_map(|direction| (-1..=1).flat_map(move |height| offsets(direction, height)));
    for (out, point) in rows
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(starts().into_iter().chain(branches))
    {
        *out = [point.x, point.y, point.z];
    }
    REACH
}

impl Garden {
    fn at(&self, p: Point) -> Terrain {
        self.region
            .index(p)
            .map_or(Terrain::Other, |i| self.terrain[i])
    }

    fn plant(&mut self, edit: &mut EditSession, point: Point, state: StateId) -> Result<()> {
        if let Some(i) = self.region.index(point)
            && self.terrain[i] == Terrain::Air
            && edit.queue(point, state, Some(self.states[i]), None)?
        {
            self.terrain[i] = Terrain::Other;
            self.states[i] = state;
        }
        Ok(())
    }

    fn vine(&mut self, edit: &mut EditSession, base: Point, mut point: Point) -> Result<()> {
        // The original recursive traversal places logs and fruit while unwinding.
        let mut branches = Vec::new();
        while in_range(base, point) && self.at(point) == Terrain::Air {
            // Both offsets use the current position, for a maximum drop of three.
            for drop in [1, 2] {
                let next = point - Point::UP * drop;
                if self.at(next) != Terrain::Air {
                    break;
                }
                point = next;
            }
            self.plant(edit, point, self.leaves)?;
            let [step, log, fruit] = offsets(
                self.noise.sample(4.) as u8,
                self.noise.sample(3.) as i32 - 1,
            );
            branches.push((point + log, point + fruit));
            if self.noise.sample(1.) >= 0.5 {
                break;
            }
            point = point + step;
        }
        for (log, fruit) in branches.into_iter().rev() {
            if self.noise.sample(1.) < 0.5 {
                self.plant(edit, log, self.log)?;
            }
            self.plant(edit, fruit, self.plant)?;
        }
        Ok(())
    }

    fn patch(&mut self, edit: &mut EditSession, point: Point) -> Result<()> {
        self.plant(edit, point, self.leaves)?;
        for offset in starts() {
            self.vine(edit, point, point + offset)?;
        }
        Ok(())
    }
}

pub(in crate::command) fn run(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let size = args.integer("[size]", 10)?;
    args.finish()?;
    call.check_radius(size)?;
    call.require_world()?;
    let origin = call.origin()?;
    let area = CuboidRegion::new(
        origin - Point::new(size, 5, size),
        origin + Point::new(size, 10, size),
    )
    .bounded(call.pos);
    // Four-block vines, one-block fruit offsets and drops of at most three.
    let margin = Point::new(5, 8, 5);
    let region = CuboidRegion::new(area.min() - margin, area.max() + margin).bounded(call.pos);
    let states = edit_session::read(call.source, region)?;
    let types = classify(call, &states)?;
    let mut garden = Garden {
        region,
        terrain: states.iter().map(|id| types[id]).collect(),
        states,
        leaves: call.block("oak_leaves[persistent=true]")?,
        log: call.block("oak_log")?,
        plant: call.block("pumpkin")?,
        noise: Noise::new(),
    };
    let mut patches = 0usize;
    let lo = area.min();
    let hi = area.max();
    call.edit(|edit| {
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                if garden.noise.sample(1.) > 0.02
                    || hi.y < region.max().y
                        && garden.at(Point::new(x, hi.y + 1, z)) != Terrain::Air
                {
                    continue;
                }
                for y in (lo.y..=hi.y).rev() {
                    let point = Point::new(x, y, z);
                    match garden.at(point) {
                        Terrain::Air => continue,
                        Terrain::Grass => {
                            garden.patch(edit, point + Point::UP)?;
                            patches += 1;
                        }
                        _ => {}
                    }
                    break;
                }
            }
        }
        Ok(())
    })?;
    call.info(format!("{patches} pumpkin patches created."))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plugin_branch_layout_is_complete_and_checks_output_size() {
        for size in [0, 119, 121] {
            let mut bad = vec![7; size];
            assert_eq!(layout(&mut bad), 0);
            assert_eq!(bad, vec![7; size]);
        }
        let mut rows = [7; 120];
        assert_eq!(layout(&mut rows), 4);
        let mut points = rows
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[x, y, z]| Point::new(x, y, z));
        assert_eq!(points.by_ref().take(4).collect::<Vec<_>>(), starts());
        for direction in 0..4 {
            for height in -1..=1 {
                assert_eq!(
                    points.by_ref().take(3).collect::<Vec<_>>(),
                    offsets(direction, height)
                );
            }
        }
        assert_eq!(points.next(), None);
    }

    #[test]
    fn vines_respect_euclidean_reach_and_horizontal_fruit_offsets() {
        let p = Point::new(22, 28, -3);
        assert!(in_range(p, p + Point::UP * 4));
        assert!(!in_range(p, p + Point::UP * 4 + Point::SOUTH));
        for t in 0..4 {
            for h in -1..=1 {
                let [next, log, fruit] = offsets(t, h);
                assert_eq!(next.y, 0);
                assert_eq!(log.y, h);
                assert_eq!(fruit.y, 0);
                assert_ne!(next, fruit);
            }
        }
    }
}
