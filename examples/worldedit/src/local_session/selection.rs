// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Read a JVM player's selection without entering a dimension, allocating
//! a command session, or retaining a borrow across a Java callback.
use super::{Actor, existing};
use crate::{math::BlockVector3 as Point, regions::Selector};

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

/// Return the required dimension byte count (zero if unassigned), publishing
/// the setup epoch, corner presence and two XYZ triples only on a complete fit.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PlayerSelection", abi = "panama")]
fn read(identity: &[u8], dimension: &mut [u8], corners: &mut [i32]) -> i32 {
    let Ok(key) = str::from_utf8(identity) else {
        return -1;
    };
    if key.is_empty() || corners.len() != 8 {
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
    publish(
        world,
        selector.setup_epoch,
        selector.previewable(),
        [selector.primary, selector.secondary],
        dimension,
        corners,
    )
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
    use crate::{local_session, regions::SelectionMode};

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
