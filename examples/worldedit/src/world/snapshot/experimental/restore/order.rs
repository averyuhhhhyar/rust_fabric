// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sparse counterpart of the command path's dense, unique-cell groups.
use std::collections::HashMap;

/// Replace (x,z) rows with two interleaved columns: the next row for each
/// position (-1 at chunk end), and the first row of each encountered chunk.
/// The latter is valid only for the returned number of chunks.
pub(super) fn link(rows: &mut [i32]) -> Option<i32> {
    if !rows.len().is_multiple_of(2) || rows.len() / 2 > 16 * 1024 * 1024 {
        return None;
    }
    let mut tails = HashMap::new();
    for row in 0..rows.len() / 2 {
        let key = (rows[2 * row] >> 4, rows[2 * row + 1] >> 4);
        rows[2 * row] = -1;
        tails.try_reserve(1).ok()?;
        let rank = tails.len();
        if let Some(previous) = tails.insert(key, row) {
            rows[2 * previous] = row as i32;
        } else {
            // rank <= row, so the head cannot overwrite an unread coordinate.
            rows[2 * rank + 1] = row as i32;
        }
    }
    Some(tails.len() as i32)
}

#[cfg(test)]
mod tests {
    use super::link;

    #[test]
    fn sparse_duplicate_and_negative_positions_are_distinct_encounters() {
        let mut rows = [-1, 0, 0, 1, -16, 15, -1, 0, 15, 0, i32::MIN, i32::MAX];
        assert_eq!(link(&mut rows), Some(3));
        assert_eq!(rows[..6], [2, 0, 4, 1, 3, 5]);
        assert_eq!([rows[6], rows[8], rows[10]], [-1; 3]);
    }

    #[test]
    fn stable_links_across_more_than_one_short_index_range() {
        let mut rows = Vec::new();
        for i in 0..70_000 {
            rows.extend([16 * (i % 31), -1]);
        }
        assert_eq!(link(&mut rows), Some(31));
        for rank in 0..31 {
            let mut row = rows[2 * rank + 1];
            for expected in (rank..70_000).step_by(31) {
                assert_eq!(row as usize, expected);
                row = rows[2 * expected];
            }
            assert_eq!(row, -1);
        }
    }

    #[test]
    fn empty_and_unpaired_input() {
        assert_eq!(link(&mut []), Some(0));
        assert_eq!(link(&mut [42]), None);
    }
}
