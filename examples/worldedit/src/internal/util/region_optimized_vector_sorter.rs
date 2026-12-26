// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Stable region-file, chunk and descending-height traversal for WorldEdit.

use crate::math::BlockVector3;

const RADIX: usize = 1 << u16::BITS;

fn key(point: BlockVector3) -> u64 {
    // 17 bits per region, 5 bits per local chunk, 20 bits for descending Y.
    // Region sign bits are flipped so an unsigned comparison visits negative
    // regions first. Keep the original Java int subtraction and widening for
    // negative heights, including its overlap with the low chunk bits.
    let region = |v: i32| (((v >> 9) as u64) & 0x1_ffff) ^ 0x1_0000;
    let chunk = |v: i32| ((v >> 4) as u64) & 31;
    (region(point.x) << 47)
        | (region(point.z) << 30)
        | (chunk(point.x) << 25)
        | (chunk(point.z) << 20)
        | (0x000f_ffff_i32.wrapping_sub(point.y) as u64)
}

pub fn sort(points: &mut [BlockVector3]) {
    sort_by_position(points, |point| point);
}

/// Sort IDs or lightweight records without moving the associated block data.
pub fn sort_by_position<T: Copy>(records: &mut [T], position: impl Fn(T) -> BlockVector3) {
    if records.len() < RADIX {
        // Avoid a histogram larger than the input for small selections.
        records.sort_by_key(|&item| key(position(item)));
        return;
    }

    let mut scratch = records.to_vec();
    let mut starts = vec![0_usize; RADIX];
    let mut digits = vec![0_u16; records.len()];
    for pass in 0..4 {
        let (src, dest) = if pass % 2 == 0 {
            (&*records, scratch.as_mut_slice())
        } else {
            (scratch.as_slice(), &mut *records)
        };
        starts.fill(0);
        for (&item, digit) in src.iter().zip(&mut digits) {
            *digit = (key(position(item)) >> (16 * pass)) as u16;
            starts[usize::from(*digit)] += 1;
        }
        let mut offset = 0;
        for count in &mut starts {
            let length = *count;
            *count = offset;
            offset += length;
        }
        for (&item, &digit) in src.iter().zip(&digits) {
            let index = &mut starts[usize::from(digit)];
            dest[*index] = item;
            *index += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descending_y_is_stable_within_a_chunk() {
        let a = BlockVector3::new(0, 9, 1);
        let b = BlockVector3::new(12, 9, 9);
        let c = BlockVector3::new(0, 10, 1);
        let d = BlockVector3::new(-1, 0, 0);
        let mut points = [a, b, d, c];
        sort(&mut points);
        assert_eq!(points, [d, c, a, b]);
    }

    #[test]
    fn original_signed_height_overlap_is_preserved() {
        assert_eq!(
            key(BlockVector3::new(0, -1, 0)),
            key(BlockVector3::new(0, -1, 16))
        );
    }

    #[test]
    fn radix_matches_stable_lexical_order_at_boundaries() {
        let mut state = 47_u32;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state as i32
        };
        for size in [0, 1, 16, RADIX - 1, RADIX, RADIX + 1] {
            let mut points: Vec<_> = (0..size)
                .map(|_| BlockVector3::new(next() % 30_000_001, next() & 511, next() % 30_000_001))
                .collect();
            let mut expected = points.clone();
            expected.sort_by_key(|p| (p.x >> 9, p.z >> 9, p.x >> 4, p.z >> 4, -p.y));
            sort(&mut points);
            assert_eq!(points, expected);
        }
    }
}
