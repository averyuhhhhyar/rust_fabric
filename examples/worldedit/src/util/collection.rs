// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit BlockMap coordinates. The Java API uses 26-bit X/Z and
//! full-width Y, unlike BlockVector3's 12-bit packed height. The two
//! primitive keys match the game's fastutil group and cell traversal.
//! Keep the Java values on their own heap, including self-references.

const REGION: u32 = (1 << 20) - 1;

#[fabric::java_export(class = "dev.rustfabric.worldedit.BlockMapIndex")]
pub(crate) fn group(x: i32, y: i32, z: i32) -> i64 {
    let high = |v: i32| i64::from((v as u32 >> 6) & REGION);
    high(x) | (high(z) << 20) | (i64::from(y as u32 >> 8) << 40)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.BlockMapIndex")]
pub(crate) fn inner(x: i32, y: i32, z: i32) -> i32 {
    (x & 63) | ((z & 63) << 6) | ((y & 255) << 12)
}

/// One JVM long carries the two sign-extended horizontal coordinates.
#[fabric::java_export(class = "dev.rustfabric.worldedit.BlockMapIndex")]
fn column(group: i64, inner: i32) -> i64 {
    let axis = |high: i64, low: i32| {
        let bits = ((high as i32) << 6) | (low & 63);
        (bits << 6) >> 6
    };
    let x = axis(group, inner);
    let z = axis(group >> 20, inner >> 6);
    i64::from(x as u32) | (i64::from(z) << 32)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.BlockMapIndex")]
fn height(group: i64, inner: i32) -> i32 {
    (((group >> 40) as i32) << 8) | ((inner >> 12) & 255)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_use_worldedit_group_and_cell_order() {
        assert_eq!(group(64, 256, 128), 1 | (2 << 20) | (1 << 40));
        assert_eq!(inner(1, 3, 2), 1 | (2 << 6) | (3 << 12));
        assert_eq!(group(-1, -1, -1), -1);
        assert_eq!(inner(-1, -1, -1), 0xfffff);
        assert_eq!(group(-1, 0, 0), group(0x3ffffff, 0, 0));
        assert_eq!(inner(-1, 0, 0), inner(0x3ffffff, 0, 0));
    }

    #[test]
    fn only_horizontal_axes_alias() {
        let points = [
            i32::MIN,
            -33_554_433,
            -33_554_432,
            -257,
            -64,
            -1,
            0,
            63,
            64,
            255,
            256,
            33_554_431,
            33_554_432,
            i32::MAX,
        ];
        let signed = |v: i32| ((v & 0x3ffffff) ^ 0x2000000) - 0x2000000;
        for x in points {
            for z in points {
                for y in points {
                    let (g, i) = (group(x, y, z), inner(x, y, z));
                    let pair = column(g, i);
                    assert_eq!(pair as i32, signed(x));
                    assert_eq!((pair >> 32) as i32, signed(z));
                    assert_eq!(height(g, i), y);
                }
            }
        }
    }
}
