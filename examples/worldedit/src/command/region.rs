// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Selection edits from RegionCommands, including boundary traversal and
//! EditSession's flood-based hollowing algorithm.
pub(super) mod order;
mod shell;
mod spline;
use super::{
    Arguments, Call,
    arguments::double,
    feedback::{PURPLE, span},
};
use crate::{
    Result, edit_session,
    function::{Mask, Pattern},
    math::BlockVector3 as Point,
    regions::{CuboidRegion, Selection},
};
use std::collections::HashSet;

pub(super) fn set(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    args.finish()?;
    let selection = call.selection()?;
    let count = call.edit(|edit| edit.set_blocks(selection, &mut pattern, None))?;
    call.info(format!("Operation completed ({count} blocks affected)."))
}

pub(super) fn replacement(call: &mut Call, args: &mut Arguments) -> Result<(Mask, Pattern)> {
    let first = args.required("<to>")?;
    let (from, to) = args
        .next()
        .map_or(("#existing", first), |second| (first, second));
    // Piston reinterprets a failed optional source as the required target.
    let mask = match call.mask(from, "[from]") {
        Ok(mask) => mask,
        Err(crate::Error::Invalid { .. }) => {
            call.parse_pattern(first, "<to>")?;
            return Err(crate::Error::usage("Too many arguments."));
        }
        Err(error) => return Err(error),
    };
    let pattern = call.parse_pattern(to, "<to>")?;
    args.finish()?;
    Ok((mask, pattern))
}

pub(super) fn replace(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let (mut mask, mut pattern) = replacement(call, args)?;
    let selection = call.selection()?;
    let count = call.edit(|edit| edit.set_blocks(selection, &mut pattern, Some(&mut mask)))?;
    call.info(format!("{count} blocks have been replaced."))
}

pub(super) fn walls_faces(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    args.finish()?;
    let selection = call.selection()?;
    let region = selection.bounds;
    region.checked_len()?;
    let walls = call.literal == "/walls";
    let count = call.edit(|edit| {
        if !selection.is_cuboid() {
            // The parser creates a single level of random choices. Cache
            // its draws and defer pure block/clipboard lookup to the write.
            if let Pattern::Random {
                choices,
                total,
                noise,
            } = &mut pattern
            {
                return shell::visit(
                    &selection,
                    walls,
                    Some(|_| noise.sample(*total)),
                    |point, pick| edit.set_pattern(point, Pattern::choose(choices, pick), None),
                );
            }
            return shell::visit(&selection, walls, None::<fn(Point) -> f64>, |point, _| {
                edit.set_pattern(point, &mut pattern, None)
            });
        }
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
    let center = call.selection()?.center_blocks().bounded(call.pos);
    let count = call.edit(|edit| edit.set_blocks(center, &mut pattern, None))?;
    call.info(format!("Center set. ({count} blocks changed)"))
}

fn check_thickness(thickness: i32) -> Result<()> {
    if thickness < 0 {
        return Err(crate::Error::message("Thickness must be >= 0"));
    }
    Ok(())
}

pub(super) fn hollow(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let thickness = args.integer("[thickness]", 0)?;
    let mut pattern = if let Some(raw) = args.next() {
        call.parse_pattern(raw, "[pattern]")?
    } else {
        Pattern::Block(call.block("air")?)
    };
    args.finish()?;
    let shape = call.selection()?;
    check_thickness(thickness)?;
    let region = shape.bounds;
    region.checked_len()?;
    if !region.min().in_world(call.pos) || !region.max().in_world(call.pos) {
        return Err(crate::Error::message("Outside the world."));
    }
    let states = edit_session::read(call.source, region)?;
    let mut solid = Vec::new();
    solid
        .try_reserve_exact(states.len())
        .map_err(|_| crate::Error::message("Too many blocks in the operation."))?;
    for state in &states {
        solid.push(
            call.state
                .blocks
                .info(call.source, *state)?
                .traits
                .legacy_solid,
        );
    }
    // The outside set is fixed before any write. With immediate
    // updates a destination mask still needs the live block on each attempt.
    let masked = call.state.mask.is_some();
    let live = masked && call.state.reorder == edit_session::reorder::Reorder::None;
    let before = (masked && !live).then_some(states);
    let protected = hollow_mask(&shape, solid, thickness, |points| {
        let mut ids = vec![0; points.len()];
        call.source.snapshot_points_into(points, &mut ids)?;
        ids.into_iter()
            .map(|raw| {
                let Some(state) = fabric::server::blocks::StateId::from_raw(raw) else {
                    // WorldEdit reads outside the build range as air.
                    return Ok(true);
                };
                Ok(!call
                    .state
                    .blocks
                    .info(call.source, state)?
                    .traits
                    .legacy_solid)
            })
            .collect()
    })?;
    let count = call.edit(|edit| {
        for p in shape.points() {
            let i = region.index(p).unwrap();
            if protected[i] {
                continue;
            }
            edit.set_pattern(p, &mut pattern, before.as_ref().map(|states| states[i]))?;
            if live {
                edit.flush()?;
            }
        }
        Ok(())
    })?;
    call.info(format!("{count} blocks have been changed."))
}

/// EditSession.recurseHollow adds a non-solid cell to the outside set
/// *before* checking the selection boundary. A neighbor beyond the
/// bounding box can touch only its originating opening, already outside.
/// It cannot affect dilation. Only isolated openings need an extra read.
fn hollow_mask(
    shape: &Selection,
    mut solid: Vec<bool>,
    thickness: i32,
    mut boundary: impl FnMut(&[[i32; 3]]) -> Result<Vec<bool>>,
) -> Result<Vec<bool>> {
    const BATCH: usize = 4096;
    let region = shape.bounds;
    if solid.iter().all(|&cell| cell) {
        // No opening can protect a cell, even when thickness is nonzero.
        solid.fill(false);
        return Ok(solid);
    }
    let outside = exterior(shape, &solid, thickness)?;
    let mut points = Vec::new();
    let mut owners = Vec::new();
    let mut flush = |points: &mut Vec<[i32; 3]>,
                     owners: &mut Vec<usize>,
                     protected: &mut [bool]|
     -> Result<()> {
        let open = boundary(points)?;
        assert_eq!(open.len(), owners.len());
        for (i, passable) in owners.drain(..).zip(open) {
            protected[i] |= passable;
        }
        points.clear();
        Ok(())
    };
    for p in shape.points() {
        let i = region.index(p).unwrap();
        let neighbors = p.neighbors();
        let opening = !solid[i] && outside[i];
        // Reuse the input storage for the final mask. Dilation has finished.
        solid[i] = neighbors
            .iter()
            .any(|q| region.index(*q).is_some_and(|j| outside[j]));
        if !opening || solid[i] {
            continue;
        }
        for q in neighbors.into_iter().filter(|&q| !region.contains(q)) {
            points.push([q.x, q.y, q.z]);
            owners.push(i);
            if points.len() == BATCH {
                flush(&mut points, &mut owners, &mut solid)?;
            }
        }
    }
    if !points.is_empty() {
        flush(&mut points, &mut owners, &mut solid)?;
    }
    Ok(solid)
}

fn exterior(shape: &Selection, solid: &[bool], thickness: i32) -> Result<Vec<bool>> {
    let bounds = shape.bounds;
    let len = bounds.checked_len()?;
    debug_assert_eq!(len, solid.len());
    // Each cell enters the queue once. Reuse the visited prefix as all
    // the sources of the first dilation layer, including off-shape cells.
    let too_large = |_| crate::Error::message("Too many blocks in the operation.");
    let mut outside = Vec::new();
    outside.try_reserve_exact(len).map_err(too_large)?;
    outside.resize(len, false);
    let mut queue = Vec::new();
    queue.try_reserve_exact(len).map_err(too_large)?;
    let size = bounds.size();
    let min = bounds.min();
    // checked_len caps each offset at 2^24 - 1. Invert the X/Z/Y
    // snapshot index instead of retaining three coordinates per cell.
    let position = |i: i32| {
        let row = i / size.x;
        min + Point::new(i % size.x, row / size.z, row % size.z)
    };
    for p in bounds.faces(false).flat_map(CuboidRegion::points) {
        let i = bounds.index(p).unwrap();
        if !solid[i] && !outside[i] {
            outside[i] = true;
            queue.push(i as i32);
        }
    }
    let mut head = 0;
    while head < queue.len() {
        let p = position(queue[head]);
        head += 1;
        // recurseHollow adds passable cells before testing membership,
        // but only propagates from members of the actual selection.
        if !shape.contains(p) {
            continue;
        }
        for q in p.neighbors() {
            if let Some(i) = bounds.index(q)
                && !solid[i]
                && !outside[i]
            {
                outside[i] = true;
                queue.push(i as i32);
            }
        }
    }
    // Each layer consumes only the preceding frontier. Even MAX_VALUE
    // thickness terminates as soon as no selected cells can be added.
    let mut start = 0;
    for _ in 1..thickness {
        let end = queue.len();
        if start == end {
            break;
        }
        for index in start..end {
            for q in position(queue[index]).neighbors() {
                if let Some(i) = bounds.index(q)
                    && !outside[i]
                    && shape.contains(q)
                {
                    outside[i] = true;
                    queue.push(i as i32);
                }
            }
        }
        start = end;
    }
    Ok(outside)
}

pub(super) fn line(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let mut pattern = call.pattern(args)?;
    let thickness = args
        .next()
        .map_or(Ok(0.), |s| double(s, "[thickness]", "any double"))?;
    args.finish()?;
    let selection = call.selection()?;
    let curve = call.literal == "/curve";
    let r = selection.bounds;
    let vertices = if let Some(vertices) = selection.hull_vertices() {
        vertices
    } else if curve {
        return Err(crate::Error::message(
            "//curve only works with convex polyhedral selections",
        ));
    } else if selection.is_cuboid() {
        vec![r.pos1, r.pos2]
    } else {
        return Err(crate::Error::message(
            "//line only works with cuboid selections or convex polyhedral selections",
        ));
    };
    if thickness < 0. {
        return Err(crate::Error::message("Thickness must be >= 0"));
    }
    call.check_radius(thickness)?;
    let reach = thickness.ceil() as i32;
    let delta = Point::new(reach, reach, reach);
    // A collinear vertex can be present in the selector backlog without
    // expanding the hull bounds. Check the path itself before rasterizing.
    check_path(&vertices, r, delta)?;
    let mut path = if curve {
        spline::sample(&vertices)?
    } else {
        draw_line(&vertices)
    };
    if curve {
        // Cubic interpolation can overshoot the control polygon.
        check_path(&path, r, delta)?;
    }
    order::visit(call.source, &mut path)?;
    let mut points = balloon(path, thickness);
    order::visit(call.source, &mut points)?;
    if args.flag('h') {
        hollow_path(&mut points);
        order::visit(call.source, &mut points)?;
    }
    let count = call.edit(|edit| {
        for point in points {
            edit.set_pattern(point, &mut pattern, None)?;
        }
        Ok(())
    })?;
    call.source.reply_styled(&[
        span(&count.to_string(), PURPLE),
        span(" blocks have been changed.", PURPLE),
    ])?;
    Ok(())
}

fn check_path<'a>(
    points: impl IntoIterator<Item = &'a Point>,
    bounds: CuboidRegion,
    delta: Point,
) -> Result<()> {
    let (min, max) = points
        .into_iter()
        .fold((bounds.min(), bounds.max()), |(lo, hi), &p| {
            (lo.min(p), hi.max(p))
        });
    CuboidRegion::new(min - delta, max + delta).checked_len()?;
    Ok(())
}

fn hollow_path(points: &mut Vec<Point>) {
    let filled: HashSet<_> = points.iter().copied().collect();
    points.retain(|p| p.neighbors().iter().any(|q| !filled.contains(q)));
}

fn balloon(path: Vec<Point>, radius: f64) -> Vec<Point> {
    if radius < 1. {
        return path;
    }
    // getBallooned visits X outermost and Z innermost. Preserve this
    // encounter order for coordinates that share a bucket.
    let width = radius.ceil() as i32;
    let mut offsets = Vec::new();
    for x in -width..=width {
        for y in -width..=width {
            for z in -width..=width {
                let delta = Point::new(x, y, z);
                if delta.squared_length() <= radius * radius {
                    offsets.push(delta);
                }
            }
        }
    }
    let mut points = order::Path::default();
    for p in path {
        for &delta in &offsets {
            points.insert(p + delta);
        }
    }
    points.points
}

fn draw_line(vertices: &[Point]) -> Vec<Point> {
    let mut points = order::Path::default();
    for &[start, end] in vertices.array_windows() {
        let d = end - start;
        let steps = d.x.abs().max(d.y.abs()).max(d.z.abs());
        for i in 0..=steps {
            // Java Math.round rounds negative half-integers toward +infinity.
            let axis = |origin, delta| {
                let value =
                    f64::from(origin) + f64::from(i) * f64::from(delta) / f64::from(steps.max(1));
                (value + 0.5).floor() as i32
            };
            let p = Point::new(axis(start.x, d.x), axis(start.y, d.y), axis(start.z, d.z));
            points.insert(p);
        }
    }
    points.points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_thickness_is_an_error_before_hollowing() {
        for n in [i32::MIN, -1] {
            assert!(
                matches!(check_thickness(n), Err(crate::Error::User(s)) if s == "Thickness must be >= 0")
            );
        }
        for n in [0, 1, 2, i32::MAX] {
            check_thickness(n).unwrap();
        }
    }

    #[test]
    fn enclosed_air_and_exposed_holes_differ() {
        let region = CuboidRegion::new(Point::ZERO, Point::new(4, 4, 4));
        let mut solid = vec![true; 125];
        let center = region.index(Point::new(2, 2, 2)).unwrap();
        solid[center] = false;
        assert!(!exterior(&region.into(), &solid, 1).unwrap()[center]);
        solid[region.index(Point::new(2, 3, 2)).unwrap()] = false;
        solid[region.index(Point::new(2, 4, 2)).unwrap()] = false;
        assert!(exterior(&region.into(), &solid, 1).unwrap()[center]);
    }

    #[test]
    fn tight_solid_has_no_exterior_but_air_border_protects_a_shell() {
        let solid = CuboidRegion::new(Point::ZERO, Point::new(4, 4, 4));
        let padded = CuboidRegion::new(Point::new(-1, -1, -1), Point::new(5, 5, 5));
        for (region, affected) in [(solid, 125), (padded, 27)] {
            let cells = region.points().map(|p| solid.contains(p)).collect();
            let mask =
                hollow_mask(&region.into(), cells, 1, |_| panic!("no isolated openings")).unwrap();
            assert_eq!(mask.iter().filter(|cell| !**cell).count(), affected);
        }
    }

    #[test]
    fn isolated_hollow_openings_use_the_actual_adjacent_material() {
        let region = CuboidRegion::new(Point::ZERO, Point::new(4, 4, 4));
        let mut cells = vec![true; 125];
        let top = region.index(Point::new(2, 4, 2)).unwrap();
        cells[top] = false;
        for open in [false, true] {
            let mask = hollow_mask(&region.into(), cells.clone(), 1, |points| {
                assert_eq!(points, &[[2, 5, 2]]);
                Ok(vec![open])
            })
            .unwrap();
            assert_eq!(mask[top], open);
            assert_eq!(
                mask.iter().filter(|protected| !**protected).count(),
                if open { 119 } else { 120 }
            );
        }
        cells[region.index(Point::new(1, 4, 2)).unwrap()] = false;
        let mask = hollow_mask(&region.into(), cells, 1, |_| {
            panic!("adjacent openings already protect each other")
        })
        .unwrap();
        assert!(mask[top]);
    }

    #[test]
    fn hollow_mask_matches_the_reference_flood_fill_including_boundary_contacts() {
        // An independent HashSet traversal follows recurseHollow in EditSession.
        let region = CuboidRegion::new(Point::ZERO, Point::new(2, 2, 2));
        let mut rng = 0x12_3456_u32;
        for _ in 0..32 {
            let solid: Vec<_> = region
                .points()
                .map(|_| {
                    rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    rng >> 30 != 0
                })
                .collect();
            let open = |p: Point| {
                region
                    .index(p)
                    .map_or_else(|| (p.x + p.y + p.z) % 3 != 0, |i| !solid[i])
            };
            let mut outside = HashSet::new();
            let mut todo: Vec<_> = region.faces(false).flat_map(CuboidRegion::points).collect();
            while let Some(p) = todo.pop() {
                if open(p) && outside.insert(p) && region.contains(p) {
                    todo.extend(p.neighbors());
                }
            }
            for thickness in 1..=3 {
                let expected: Vec<_> = region
                    .points()
                    .map(|p| p.neighbors().iter().any(|q| outside.contains(q)))
                    .collect();
                let mask = hollow_mask(&region.into(), solid.clone(), thickness, |points| {
                    Ok(points
                        .iter()
                        .map(|&[x, y, z]| open(Point::new(x, y, z)))
                        .collect())
                })
                .unwrap();
                assert_eq!(mask, expected);
                outside.extend(
                    region
                        .points()
                        .zip(expected)
                        .filter_map(|(p, touch)| touch.then_some(p)),
                );
            }
        }
    }

    #[test]
    fn off_sphere_opening_protects_the_adjacent_member_without_flooding_inward() {
        use crate::regions::{SelectionMode, Selector};
        let mut selector = Selector::default();
        selector.switch(SelectionMode::parse("sphere").unwrap());
        selector.update(false, Point::ZERO);
        selector.update(true, Point::EAST * 3);
        let shape = selector.selection().unwrap();
        let bounds = shape.bounds;
        let edge = Point::new(3, 2, 0);
        let near = edge - Point::EAST;
        let inner = near - Point::EAST;
        assert!(!shape.contains(edge));
        assert!(shape.contains(near));
        let cells: Vec<_> = bounds.points().map(|p| p != edge && p != near).collect();
        let mask = hollow_mask(&shape, cells.clone(), 1, |_| panic!("off-sphere opening")).unwrap();
        assert!(mask[bounds.index(near).unwrap()]);
        assert!(!mask[bounds.index(inner).unwrap()]);
        let mask = hollow_mask(&shape, cells, 2, |_| panic!("no isolated opening")).unwrap();
        assert!(mask[bounds.index(inner).unwrap()]);
    }

    #[test]
    fn dilation_stops_at_exhaustion_and_never_crosses_the_allocation_limit() {
        let bounds = CuboidRegion::new(Point::ZERO, Point::new(8191, 0, 0));
        let mut solid = vec![true; 8192];
        solid[0] = false;
        let mask = hollow_mask(&bounds.into(), solid, i32::MAX, |_| {
            panic!("whole line protected")
        })
        .unwrap();
        assert!(mask.into_iter().all(|cell| cell));
        let huge = CuboidRegion::new(Point::ZERO, Point::new(i32::MAX, 0, 0));
        assert!(exterior(&huge.into(), &[], i32::MAX).is_err());
    }

    #[test]
    fn isolated_openings_use_bounded_batches_and_propagate_read_errors() {
        let bounds = CuboidRegion::new(Point::ZERO, Point::new(4095, 0, 0));
        let cells = bounds.points().map(|p| p.x % 2 == 0).collect();
        let mut batches = 0;
        let result = hollow_mask(&bounds.into(), cells, 1, |points| {
            assert_eq!(points.len(), 4096);
            batches += 1;
            if batches == 2 {
                return Err(crate::Error::message("read failed"));
            }
            Ok(vec![false; points.len()])
        });
        assert_eq!(batches, 2);
        assert!(matches!(result,Err(crate::Error::User(s)) if s=="read failed"));
    }

    #[test]
    fn filled_and_hollow_paths_match_three_and_four_point_selections() {
        let vertices = [
            Point::new(31, 159, 30),
            Point::new(34, 159, 30),
            Point::new(31, 159, 33),
            Point::new(32, 162, 31),
        ];
        for (count, line, curve) in [
            (3, [7, 35, 28, 72, 59], [9, 42, 33, 80, 66]),
            (4, [10, 49, 39, 100, 75], [16, 68, 49, 119, 86]),
        ] {
            let v = &vertices[..count];
            for (path, expected) in [(draw_line(v), line), (spline::sample(v).unwrap(), curve)] {
                let mut sizes = vec![path.len()];
                for radius in [1., 1.5] {
                    let mut filled = balloon(path.clone(), radius);
                    sizes.push(filled.len());
                    hollow_path(&mut filled);
                    sizes.push(filled.len());
                }
                assert_eq!(sizes, expected);
            }
        }
    }

    #[test]
    fn polyline_keeps_vertex_order_and_unions_its_segment_endpoints() {
        let vertices = [Point::ZERO, Point::EAST, Point::EAST + Point::UP, Point::UP];
        let path = draw_line(&vertices);
        assert_eq!(path, vertices);
        assert_eq!(balloon(path, 1.).len(), 20);
    }

    #[test]
    fn old_and_new_buckets_both_affect_the_first_two_writes() {
        let path = draw_line(&[Point::new(31, 159, 30), Point::new(34, 162, 33)]);
        for (radius, shell, first, second) in [
            (0., false, (33, 161, 32), (34, 162, 33)),
            (1., false, (33, 161, 32), (34, 163, 33)),
            (1., true, (34, 163, 33), (32, 159, 31)),
        ] {
            let mut ordered = path.clone();
            assert!(order::order(&mut ordered));
            let mut filled = balloon(ordered, radius);
            assert!(order::order(&mut filled));
            if shell {
                hollow_path(&mut filled);
                assert!(order::order(&mut filled));
            }
            assert_eq!(
                filled[..2],
                [first, second].map(|(x, y, z)| Point::new(x, y, z))
            );
        }
    }

    #[test]
    fn complete_curve_visits_match_record_set_traversal_across_resizes() {
        // Full list hashes from the managed JDK with BlockVector3 and
        // KochanekBartelsInterpolation, for filled and then hollow paths.
        fn digest(positions: &[Point]) -> u32 {
            positions.iter().fold(1u32, |hash, p| {
                let record = (961 * i64::from(p.x) + 31 * i64::from(p.y) + i64::from(p.z)) as u32;
                hash.wrapping_mul(31).wrapping_add(record)
            })
        }
        for (base, expected) in [
            (
                Point::new(31, 159, 30),
                [
                    (0x4ae7273d, 0x4ae7273d),
                    (0x178ac750, 0xcbb289fb),
                    (0x15763aeb, 0xa3fac665),
                ],
            ),
            (
                Point::new(-16_750_809, 155, 28_322_196),
                [
                    (0x49b6dfe7, 0x49b6dfe7),
                    (0xe564838c, 0x1d18d9fd),
                    (0xfe74bd07, 0x7284c94b),
                ],
            ),
        ] {
            let vertices = [(0, 0, 0), (3, 0, 0), (0, 0, 3), (1, 3, 1)]
                .map(|(x, y, z)| base + Point::new(x, y, z));
            let mut path = spline::sample(&vertices).unwrap();
            assert!(order::order(&mut path));
            for (radius, (filled, shell)) in [0., 1., 1.5].into_iter().zip(expected) {
                let mut points = balloon(path.clone(), radius);
                assert!(order::order(&mut points));
                assert_eq!(digest(&points), filled);
                hollow_path(&mut points);
                assert!(order::order(&mut points));
                assert_eq!(digest(&points), shell);
            }
        }
    }

    #[test]
    fn negative_midpoints_round_like_java() {
        let p = draw_line(&[Point::new(-2, 0, 0), Point::new(-1, 0, 2)]);
        assert!(p.contains(&Point::new(-1, 0, 1)));
        assert_eq!(p.len(), 3);
    }
}
