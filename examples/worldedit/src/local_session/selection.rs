// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Read a JVM player's selection without entering a dimension, allocating
//! a command session, or retaining a borrow across a Java callback.
use super::{Actor, existing};
use crate::{
    math::BlockVector3 as Point,
    regions::{SelectionMode, Selector, round::Kind},
};

impl Actor {
    pub(crate) fn assigned_selection(&self) -> Option<(&str, &Selector)> {
        if let Some(world) = self.current.as_deref()
            && let Some(state) = self.worlds.get(world)
            && state.selector.assigned
        {
            return Some((world, &state.selector));
        }
        self.saved_selector
            .as_ref()
            .map(|(world, selector)| (world.as_str(), selector))
    }
}

/// Return the required dimension byte count (zero if unassigned). Legacy
/// eight-word reads remain cuboid-only. Longer frames append a vertex count
/// and XZ pairs, round coordinates, or a convex mesh. A negative required word
/// count requests growth. -1 and -2 remain invalid input and an outstanding
/// mutation. Never publish a prefix.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PlayerSelection", abi = "panama")]
fn read(identity: &[u8], dimension: &mut [u8], corners: &mut [i32]) -> i32 {
    let Ok(key) = str::from_utf8(identity) else {
        return -1;
    };
    if key.is_empty() || corners.len() < 8 {
        return -1;
    }
    let Some(owner) = existing(key) else {
        return 0;
    };
    let Ok(actor) = owner.try_borrow() else {
        return -2;
    };
    let Some((world, selector)) = actor.assigned_selection() else {
        return 0;
    };
    let Ok(size) = i32::try_from(world.len()) else {
        return -1;
    };
    if dimension.len() < world.len() {
        return size;
    }
    let (header, extra) = corners.split_at_mut(8);
    if !extra.is_empty() {
        if selector.mode() == SelectionMode::Convex {
            let [active, deferred, faces] = match selector.write_mesh(extra) {
                Ok(counts) => counts,
                Err(code) => return code,
            };
            let first = selector.primary.unwrap_or_default();
            let flags = 28 | i32::from(selector.primary.is_some());
            header.copy_from_slice(&[
                selector.setup_epoch as i32,
                flags,
                first.x,
                first.y,
                first.z,
                active,
                deferred,
                faces,
            ]);
            dimension[..world.len()].copy_from_slice(world.as_bytes());
            return size;
        }
        if let SelectionMode::Round(kind) = selector.mode() {
            let mode = match kind {
                Kind::Cylinder => 16,
                Kind::Ellipsoid => 20,
                Kind::Sphere => 24,
            };
            let points = selector.round_view();
            let flags =
                mode | i32::from(points.is_some()) | (i32::from(selector.secondary.is_some()) << 1);
            let [a, b] = points.unwrap_or_default();
            dimension[..world.len()].copy_from_slice(world.as_bytes());
            header.copy_from_slice(&[
                selector.setup_epoch as i32,
                flags,
                a.x,
                a.y,
                a.z,
                b.x,
                b.y,
                b.z,
            ]);
            extra[0] = 0;
            return size;
        }
        if let SelectionMode::Polygon { extend } = selector.mode() {
            let view = selector.polygon_view();
            let Ok(count) = i32::try_from(view.vertices.len()) else {
                return -1;
            };
            let Some(words) = count.checked_mul(2).and_then(|n| n.checked_add(9)) else {
                return -1;
            };
            if extra.len() < words as usize - 8 {
                return -words;
            }
            let p = selector.primary.unwrap_or_default();
            let flags = 8 | (i32::from(extend) << 2) | i32::from(selector.primary.is_some());
            let [low, high] = view.height;
            dimension[..world.len()].copy_from_slice(world.as_bytes());
            header.copy_from_slice(&[
                selector.setup_epoch as i32,
                flags,
                p.x,
                p.y,
                p.z,
                low,
                high,
                0,
            ]);
            extra[0] = count;
            for (pair, &(x, z)) in extra[1..]
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(view.vertices)
            {
                pair.copy_from_slice(&[x, z]);
            }
            return size;
        }
        extra[0] = 0;
    }
    let result = publish(
        world,
        selector.setup_epoch,
        selector.previewable(),
        [selector.primary, selector.secondary],
        dimension,
        header,
    );
    if !extra.is_empty() && selector.mode() == SelectionMode::Extend {
        header[1] |= 4;
    }
    result
}

fn publish(
    world: &str,
    epoch: u32,
    cuboid: bool,
    points: [Option<Point>; 2],
    dimension: &mut [u8],
    corners: &mut [i32],
) -> i32 {
    let Ok(size) = i32::try_from(world.len()) else {
        return -1;
    };
    if let Some(bytes) = dimension.get_mut(..world.len()) {
        let a = points[0].unwrap_or_default();
        let b = points[1].unwrap_or_default();
        // Never present a non-cuboid's bounding box as its selected region.
        let flags = if cuboid {
            i32::from(points[0].is_some()) | (i32::from(points[1].is_some()) << 1)
        } else {
            -1
        };
        bytes.copy_from_slice(world.as_bytes());
        corners.copy_from_slice(&[epoch as i32, flags, a.x, a.y, a.z, b.x, b.y, b.z]);
    }
    size
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_session;

    #[test]
    fn convex_frames_preserve_backlog_and_cached_face_without_partial_writes() {
        local_session::clear();
        let owner = local_session::for_actor("mesh".into());
        let mut name = [42; 6];
        let mut frame = [99; 68];
        {
            let mut actor = owner.borrow_mut();
            let selector = &mut actor.in_world("test:b".into()).0.selector;
            selector.switch(SelectionMode::Convex);
            selector.update(false, Point::ZERO);
            selector.update(true, Point::EAST);
            selector.update(true, Point::new(2, 0, 0));
        }
        assert_eq!(read(b"mesh", &mut name, &mut frame[..17]), -18);
        assert_eq!(name, [42; 6]);
        assert_eq!(frame, [99; 68]);
        assert_eq!(read(b"mesh", &mut name, &mut frame), 6);
        assert_eq!(&frame[1..9], &[29, 0, 0, 0, 2, 1, 0, 0]);
        assert_eq!(&frame[9..18], &[0, 0, 0, 1, 0, 0, 2, 0, 0]);
        {
            let mut actor = owner.borrow_mut();
            let selector = &mut actor.current_mut().unwrap().selector;
            selector.update(false, Point::ZERO);
            selector.update(true, Point::EAST);
            selector.update(true, Point::UP);
            selector.update(true, Point::SOUTH);
        }
        let before = frame;
        assert_eq!(read(b"mesh", &mut name, &mut frame[..65]), -66);
        assert_eq!(frame, before);
        assert_eq!(read(b"mesh", &mut name, &mut frame), 6);
        assert_eq!(&frame[1..9], &[29, 0, 0, 0, 4, 0, 4, 1]);
        assert_eq!(&frame[57..], &[0, 0, 0, 1, 0, 0, 0, 1, 0, 99, 99]);
        assert_eq!(read(b"mesh", &mut name, &mut frame[..8]), 6);
        assert_eq!(frame[1], -1);
        local_session::clear();
    }

    #[test]
    fn round_frames_distinguish_height_from_radius_and_incomplete_centers() {
        local_session::clear();
        let owner = local_session::for_actor("round".into());
        let mut name = [0; 6];
        let mut frame = [99; 10];
        let mut check = |mode, expected: &[i32]| {
            {
                let mut actor = owner.borrow_mut();
                let selector = &mut actor.in_world("test:a".into()).0.selector;
                selector.clear();
                selector.switch(SelectionMode::Round(mode));
                selector.update(false, Point::new(-4, 17, 3));
            }
            assert_eq!(read(b"round", &mut name, &mut frame), 6);
            assert_eq!(frame[1], expected[0] - 2);
            owner
                .borrow_mut()
                .current_mut()
                .unwrap()
                .selector
                .update(true, Point::new(-1, 13, 3));
            assert_eq!(read(b"round", &mut name, &mut frame), 6);
            assert_eq!(&frame[1..8], expected);
            assert_eq!(&frame[8..], &[0, 99]);
            assert_eq!(read(b"round", &mut name, &mut frame[..8]), 6);
            assert_eq!(frame[1], -1);
        };
        check(Kind::Cylinder, &[19, -4, 13, 3, 3, 17, 0]);
        check(Kind::Ellipsoid, &[23, -4, 17, 3, 3, 4, 0]);
        check(Kind::Sphere, &[27, -4, 17, 3, 5, 5, 5]);
        local_session::clear();
    }

    #[test]
    fn polygon_reads_are_atomic_and_preserve_partial_and_extended_shapes() {
        local_session::clear();
        let owner = local_session::for_actor("user".into());
        let key = b"user";
        let mut name = [42; 6];
        let mut frame = [99; 16];
        {
            let mut actor = owner.borrow_mut();
            let selector = &mut actor.in_world("test:a".into()).0.selector;
            selector.switch(SelectionMode::Polygon { extend: true });
            selector.update(true, Point::new(-3, -64, 0));
        }
        assert_eq!(read(key, &mut name[..5], &mut frame), 6);
        assert_eq!(read(key, &mut name, &mut frame[..9]), -11);
        assert_eq!(frame, [99; 16]);
        assert_eq!(name, [42; 6]);
        assert_eq!(read(key, &mut name, &mut frame), 6);
        assert_eq!(&frame[1..11], &[12, 0, 0, 0, -64, -64, 0, 1, -3, 0]);
        {
            let mut actor = owner.borrow_mut();
            let selector = &mut actor.current_mut().unwrap().selector;
            selector.update(false, Point::new(2, 15, 3));
            selector.update(true, Point::new(4, 319, 7));
            selector.update(true, Point::new(-7, -4, 8));
        }
        let before = frame;
        assert_eq!(read(key, &mut name, &mut frame[..14]), -15);
        assert_eq!(frame, before);
        assert_eq!(read(key, &mut name, &mut frame), 6);
        assert_eq!(&frame[1..9], &[13, 2, 15, 3, -4, 319, 0, 3]);
        assert_eq!(&frame[9..], &[2, 3, 4, 7, -7, 8, 99]);
        assert_eq!(read(key, &mut name, &mut frame[..8]), 6);
        assert_eq!(frame[1], -1);
        owner.borrow_mut().in_world("test:b".into());
        assert_eq!(read(key, &mut name, &mut frame), 6);
        assert_eq!(&name, b"test:a");
        assert_eq!(frame[1], 13);
        {
            let mut actor = owner.borrow_mut();
            let selector = &mut actor.current_mut().unwrap().selector;
            selector.switch(SelectionMode::Extend);
            selector.update(true, Point::new(-3, 24, 7));
        }
        assert_eq!(read(key, &mut name, &mut frame), 6);
        assert_eq!(frame[1], 7);
        assert_eq!(frame[8], 0);
        assert_eq!(&name, b"test:b");
        local_session::clear();
    }

    #[test]
    fn all_corner_combinations_preserve_signed_coordinates_and_reject_non_cuboids() {
        let points = [Point::new(i32::MAX, -64, 0), Point::new(i32::MIN, 319, -1)];
        let mut name = [42; 6];
        let mut slots = [99; 8];
        for flags in 0..=3 {
            let corners = [
                (flags & 1 != 0).then_some(points[0]),
                (flags & 2 != 0).then_some(points[1]),
            ];
            assert_eq!(
                publish(
                    "test:a",
                    u32::MAX,
                    true,
                    corners,
                    &mut name[..5],
                    &mut slots
                ),
                6
            );
            assert_eq!(name, [42; 6]);
            assert_eq!(slots, [99; 8]);
            assert_eq!(
                publish("test:a", u32::MAX, true, corners, &mut name, &mut slots),
                6
            );
            assert_eq!(&name, b"test:a");
            assert_eq!(slots[0..2], [-1, flags]);
            for (index, point) in corners.into_iter().enumerate() {
                let p = point.unwrap_or_default();
                assert_eq!(slots[2 + index * 3..5 + index * 3], [p.x, p.y, p.z]);
            }
            assert_eq!(
                publish("test:a", 0, false, corners, &mut name, &mut slots),
                6
            );
            assert_eq!(slots[1], -1);
            slots.fill(99);
            name.fill(42);
        }
    }

    #[test]
    fn reads_follow_the_assigned_world_and_reject_nested_mutation() {
        local_session::clear();
        let mut name = [0; 16];
        let mut corners = [99; 8];
        let key = b"player";
        assert_eq!(read(key, &mut name, &mut corners), 0);
        assert!(existing("player").is_none());
        let owner = local_session::for_actor("player".into());
        {
            let mut actor = owner.borrow_mut();
            assert_eq!(read(key, &mut name, &mut corners), -2);
            let selector = &mut actor.in_world("test:a".into()).0.selector;
            selector.set(false, Point::new(-8, -64, 2)).unwrap();
        }
        assert_eq!(read(key, &mut name[..3], &mut corners), 6);
        assert_eq!(corners, [99; 8]);
        assert_eq!(name, [0; 16]);
        assert_eq!(read(key, &mut name, &mut corners[..7]), -1);
        assert_eq!(read(key, &mut name, &mut corners), 6);
        assert_eq!(corners, [0, 1, -8, -64, 2, 0, 0, 0]);
        owner.borrow_mut().in_world("test:b".into());
        assert_eq!(read(key, &mut name, &mut corners), 6);
        assert_eq!(&name[..6], b"test:a");
        assert_eq!(owner.borrow().current.as_deref(), Some("test:b"));
        let point = Point::new(0, 319, -1);
        owner
            .borrow_mut()
            .current_mut()
            .unwrap()
            .selector
            .set(true, point)
            .unwrap();
        assert_eq!(read(key, &mut name, &mut corners), 6);
        assert_eq!(&name[..6], b"test:b");
        assert_eq!(corners, [0, 2, 0, 0, 0, 0, 319, -1]);
        owner.borrow_mut().current_mut().unwrap().selector.clear();
        assert_eq!(read(key, &mut name, &mut corners), 6);
        assert_eq!(corners, [1, 0, 0, 0, 0, 0, 0, 0]);
        owner
            .borrow_mut()
            .current_mut()
            .unwrap()
            .selector
            .switch(SelectionMode::Convex);
        assert_eq!(read(key, &mut name, &mut corners), 6);
        assert_eq!(corners[1], -1);
        local_session::clear();
        assert_eq!(read(key, &mut name, &mut corners), 0);
    }
}
