// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Convert the JVM's row-major, top-left pixels to WorldEdit's height
//! samples. Commands call this directly. Java callers cross once per size.

#[fabric::java_export(class = "dev.rustfabric.worldedit.AssetColors", abi = "panama")]
pub(crate) fn orient(pixels: &mut [i32], side: i32) -> bool {
    if !(1..=512).contains(&side) {
        return false;
    }
    let width = side as usize;
    if pixels.len() != width * width {
        return false;
    }
    for pixel in &mut *pixels {
        let [b, g, r, _] = pixel.to_le_bytes();
        *pixel = i32::from(r) + i32::from(g) + i32::from(b);
    }
    // Transpose then reverse each completed row. The output is indexed
    // by x * side + z, where z = side - 1 - image_y.
    for x in 0..width {
        let start = x * width;
        for y in x + 1..width {
            pixels.swap(start + y, y * width + x);
        }
        pixels[start..start + width].reverse();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_and_order_match_the_height_brush() {
        for side in [1, 2, 3, 32, 65, 512] {
            let original = (0..side * side)
                .map(|n: i32| n.wrapping_mul(123_456_781))
                .collect::<Vec<_>>();
            let mut samples = original.clone();
            assert!(orient(&mut samples, side));
            for x in 0..side {
                for y in 0..side {
                    let rgb = original[(y * side + x) as usize];
                    let expected = (rgb & 255) + ((rgb >> 8) & 255) + ((rgb >> 16) & 255);
                    assert_eq!(samples[(x * side + side - y - 1) as usize], expected);
                }
            }
        }
    }

    #[test]
    fn invalid_shape_does_not_touch_storage() {
        let mut short = [-1; 3];
        for side in [i32::MIN, -1, 0, 1, 2, 513, i32::MAX] {
            assert!(!orient(&mut short, side));
            assert_eq!(short, [-1; 3]);
        }
        assert!(!orient(&mut [], 0));
    }
}
