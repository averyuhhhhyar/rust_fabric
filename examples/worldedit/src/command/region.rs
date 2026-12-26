// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Selection edits from RegionCommands, including boundary traversal and
//! EditSession's flood-based hollowing algorithm.
use super::{Arguments, Call, arguments::double};
use crate::{
    Result, edit_session, function::Pattern, math::BlockVector3 as Point, regions::CuboidRegion,
};
use std::collections::{HashSet, VecDeque};

pub(super) fn set(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    args.finish()?;
    let region = call.region()?;
    let count = call.edit(|edit| edit.set_blocks(region, &mut pattern, None))?;
    call.info(format!("Operation completed ({count} blocks affected)."))
}

pub(super) fn replace(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let first = args.required("<to>")?;
    let (from, to) = args
        .next()
        .map_or(("#existing", first), |second| (first, second));
    // Piston reinterprets a failed optional source as the required target.
    let mut mask = match call.mask(from, "[from]") {
        Ok(mask) => mask,
        Err(crate::Error::Invalid { .. }) => {
            Pattern::parse(&mut call.state.blocks, call.source, first, "<to>")?;
            return Err(crate::Error::usage("Too many arguments."));
        }
        Err(error) => return Err(error),
    };
    let mut pattern = Pattern::parse(&mut call.state.blocks, call.source, to, "<to>")?;
    args.finish()?;
    let region = call.region()?;
    let count = call.edit(|edit| edit.set_blocks(region, &mut pattern, Some(&mut mask)))?;
    call.info(format!("{count} blocks have been replaced."))
}

pub(super) fn walls_faces(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    args.finish()?;
    let region = call.region()?;
    region.checked_len()?;
    let walls = call.literal == "/walls";
    let count = call.edit(|edit| {
        // Each face is a separate cuboid. Edges and corners count more than once.
        for face in region.faces(walls) {
            edit.set_blocks(face, &mut pattern, None)?;
        }
        Ok(())
    })?;
    call.info(format!("{count} blocks have been changed."))
}

pub(super) fn center(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    args.finish()?;
    let region = call.region()?;
    let c = |a, b| (f64::from(a) + f64::from(b)) / 2.;
    let (a, b) = (region.pos1, region.pos2);
    let (x, y, z) = (c(a.x, b.x), c(a.y, b.y), c(a.z, b.z));
    let center = CuboidRegion::new(
        Point::new(x as i32, y as i32, z as i32),
        Point::new(x.round() as i32, y.round() as i32, z.round() as i32),
    );
    let count = call.edit(|edit| edit.set_blocks(center, &mut pattern, None))?;
    call.info(format!("Center set. ({count} blocks changed)"))
}

pub(super) fn hollow(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let thickness = args.integer("[thickness]", 0)?.max(1);
    let mut pattern = if let Some(raw) = args.next() {
        Pattern::parse(&mut call.state.blocks, call.source, raw, "[pattern]")?
    } else {
        Pattern::Block(call.block("air")?)
    };
    args.finish()?;
    let region = call.region()?;
    let states = edit_session::read(call.source, region)?;
    let mut solid = Vec::with_capacity(states.len());
    for state in &states {
        solid.push(
            call.state
                .blocks
                .info(call.source, *state)?
                .traits
                .legacy_solid,
        );
    }
    let outside = exterior(region, &solid, thickness);
    let count = call.edit(|edit| {
        for (i, p) in region.points().enumerate() {
            if p.neighbors()
                .iter()
                .any(|q| region.index(*q).is_some_and(|idx| outside[idx]))
            {
                continue;
            }
            edit.set_known(p, pattern.next(), Some(states[i]))?;
        }
        Ok(())
    })?;
    call.info(format!("{count} blocks have been changed."))
}

fn exterior(region: CuboidRegion, solid: &[bool], thickness: i32) -> Vec<bool> {
    let mut outside = vec![false; solid.len()];
    let mut queue = VecDeque::new();
    for p in region.faces(false).flat_map(CuboidRegion::points) {
        if let Some(i) = region.index(p)
            && !solid[i]
            && !outside[i]
        {
            outside[i] = true;
            queue.push_back(p);
        }
    }
    while let Some(p) = queue.pop_front() {
        for q in p.neighbors() {
            if let Some(i) = region.index(q)
                && !solid[i]
                && !outside[i]
            {
                outside[i] = true;
                queue.push_back(q);
            }
        }
    }
    // Dilation is layer-by-layer. Never use a newly added cell while deciding
    // whether an adjacent cell belongs in the same layer.
    for _ in 1..thickness {
        let mut layer = Vec::new();
        for (i, p) in region.points().enumerate() {
            if !outside[i]
                && p.neighbors()
                    .iter()
                    .any(|q| region.index(*q).is_some_and(|j| outside[j]))
            {
                layer.push(i);
            }
        }
        if layer.is_empty() {
            break;
        }
        for i in layer {
            outside[i] = true;
        }
    }
    outside
}

pub(super) fn line(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    let thickness = args
        .next()
        .map_or(Ok(0.), |s| double(s, "[thickness]", "any double"))?
        .max(0.);
    args.finish()?;
    let r = call.region()?;
    let reach = thickness.ceil() as i32;
    let delta = Point::new(reach, reach, reach);
    CuboidRegion::new(r.min() - delta, r.max() + delta).checked_len()?;
    let points = draw_line(r.pos1, r.pos2, thickness);
    let count = call.edit(|edit| {
        for &point in &points {
            if args.flag('h') && point.neighbors().iter().all(|p| points.contains(p)) {
                continue;
            }
            edit.set(point, pattern.next())?;
        }
        Ok(())
    })?;
    call.info(format!("{count} blocks have been changed."))
}

fn draw_line(start: Point, end: Point, radius: f64) -> HashSet<Point> {
    let d = end - start;
    let steps = d.x.abs().max(d.y.abs()).max(d.z.abs());
    let width = radius.ceil() as i32;
    let bound = Point::new(width, width, width);
    let offsets: Vec<_> = CuboidRegion::new(-bound, bound)
        .points()
        .filter(|p| p.squared_length() <= radius * radius)
        .collect();
    let mut points = HashSet::new();
    for i in 0..=steps {
        // Java Math.round rounds negative half-integers toward +infinity.
        let axis = |origin, delta| {
            let value =
                f64::from(origin) + f64::from(i) * f64::from(delta) / f64::from(steps.max(1));
            (value + 0.5).floor() as i32
        };
        let p = Point::new(axis(start.x, d.x), axis(start.y, d.y), axis(start.z, d.z));
        points.extend(offsets.iter().map(|delta| p + *delta));
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enclosed_air_and_exposed_holes_differ() {
        let region = CuboidRegion::new(Point::ZERO, Point::new(4, 4, 4));
        let mut solid = vec![true; 125];
        let center = region.index(Point::new(2, 2, 2)).unwrap();
        solid[center] = false;
        assert!(!exterior(region, &solid, 1)[center]);
        solid[region.index(Point::new(2, 3, 2)).unwrap()] = false;
        solid[region.index(Point::new(2, 4, 2)).unwrap()] = false;
        assert!(exterior(region, &solid, 1)[center]);
    }

    #[test]
    fn negative_midpoints_round_like_java() {
        let p = draw_line(Point::new(-2, 0, 0), Point::new(-1, 0, 2), 0.);
        assert!(p.contains(&Point::new(-1, 0, 1)));
        assert_eq!(p.len(), 3);
    }
}
