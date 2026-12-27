// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Value-only JVM conversions. No array allocation, live world lookup or
//! native handle retained by a Java Location.

use crate::util::location::{Location, project};
use fabric::java::{JObject, Java};

#[fabric::java_method(
    class = "com.sk89q.worldedit.math.Vector3",
    name = "at",
    descriptor = "(DDD)Lcom/sk89q/worldedit/math/Vector3;"
)]
fn vector<'a>(java: &mut Java<'_, 'a>, x: f64, y: f64, z: f64) -> fabric::Result<JObject<'a>> {}

#[fabric::java_export(class = "dev.rustfabric.worldedit.LocationValues")]
fn direction<'a>(
    java: &mut Java<'_, 'a>,
    sin_yaw: f64,
    cos_yaw: f64,
    sin_pitch: f64,
    cos_pitch: f64,
) -> fabric::Result<JObject<'a>> {
    let [x, y, z] = project((sin_yaw, cos_yaw), (sin_pitch, cos_pitch));
    vector(java, x, y, z)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.LocationValues")]
fn angles(x: f64, y: f64, z: f64) -> i64 {
    let facing = Location::new((), [0.0; 3]).with_direction([x, y, z]);
    (i64::from(facing.yaw().to_bits()) << 32) | i64::from(facing.pitch().to_bits())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_float_fields_fit_one_jvm_long() {
        for (facing, yaw, pitch) in [
            ([0.0, 1.0, 0.0], 0.0_f32, -90.0_f32),
            ([1.0, 0.0, 0.0], 270.0, -0.0),
            ([0.0, 0.0, 0.0], 0.0, 90.0),
        ] {
            let [x, y, z] = facing;
            let packed = angles(x, y, z);
            assert_eq!((packed >> 32) as u32, yaw.to_bits());
            assert_eq!(packed as u32, pitch.to_bits());
        }
    }
}
