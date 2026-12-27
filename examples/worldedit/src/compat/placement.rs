// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The JVM resolves the selected anchor and permissions before crossing the boundary.
//! Apply the same signed coordinate arithmetic used by LocalSession::placement.

use crate::math::BlockVector3 as Point;
use fabric::java::{JObject, Java};

#[fabric::java_method(
    class = "com.sk89q.worldedit.math.BlockVector3",
    name = "at",
    descriptor = "(III)Lcom/sk89q/worldedit/math/BlockVector3;"
)]
fn point<'a>(java: &mut Java<'_, 'a>, x: i32, y: i32, z: i32) -> fabric::Result<JObject<'a>> {}

#[fabric::java_export(class = "dev.rustfabric.worldedit.PlacementValues")]
fn shift<'a>(
    java: &mut Java<'_, 'a>,
    x: i32,
    y: i32,
    z: i32,
    dx: i32,
    dy: i32,
    dz: i32,
) -> fabric::Result<JObject<'a>> {
    let position = Point::new(x, y, z).wrapping_add(Point::new(dx, dy, dz));
    point(java, position.x, position.y, position.z)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.PlacementValues")]
fn limit(bypass: bool, preferred: i32, cap: i32) -> i32 {
    // The override bypasses the administrator cap, but keeps a positive default.
    let selected = if bypass || cap < 0 {
        preferred
    } else if preferred < 0 {
        cap
    } else {
        preferred.min(cap)
    };
    selected.max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_limits_keep_the_default_when_only_the_cap_is_overridden() {
        assert_eq!(limit(false, -1, 20), 20);
        assert_eq!(limit(true, -1, 20), 0);
        assert_eq!(limit(false, 50, 20), 20);
        assert_eq!(limit(true, 50, 20), 50);
        assert_eq!(limit(false, 50, -1), 50);
        assert_eq!(limit(false, 0, 20), 0);
        assert_eq!(limit(false, 50, 0), 0);
        assert_eq!(limit(false, i32::MIN, -1), 0);
    }
}
