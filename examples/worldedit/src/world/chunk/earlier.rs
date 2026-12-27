// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Disk formats preceding the padded array codec. Decode one JVM array at a time.

/// Pre-1.16 indices may span words. Return the usable prefix so the JVM
/// adapter can report an earlier invalid palette index before a short table.
#[fabric::java_export(class = "dev.rustfabric.worldedit.EarlierSections", abi = "panama")]
fn contiguous(words: &[i64], palette: i32, output: &mut [i32]) -> i32 {
    if !(0..=1 << 30).contains(&palette) || output.len() > i32::MAX as usize {
        return -1;
    }
    let bits = (palette.max(16) - 1).ilog2() as usize + 1;
    let mask = (1_u64 << bits) - 1;
    for (i, item) in output.iter_mut().enumerate() {
        let bit = i * bits;
        let offset = bit % 64;
        let Some(&low) = words.get(bit / 64) else {
            return i as i32;
        };
        let mut value = (low as u64) >> offset;
        if offset + bits > 64 {
            let Some(&high) = words.get(bit / 64 + 1) else {
                return i as i32;
            };
            value |= (high as u64) << (64 - offset);
        }
        *item = (value & mask) as i32;
    }
    output.len() as i32
}

fn nibble(byte: u8, index: usize) -> i32 {
    i32::from((byte >> (4 * (index & 1))) & 15)
}

/// Return signed legacy IDs and the four metadata bits in one integer.
/// OldChunk uses signed Java bytes. AnvilChunk combines unsigned IDs
/// with Add nibbles and indexes Data by i >> 2 in the pinned source.
#[fabric::java_export(class = "dev.rustfabric.worldedit.EarlierSections", abi = "panama")]
fn nibbles(blocks: &[u8], data: &[u8], add: &[u8], output: &mut [i32]) -> bool {
    if !matches!(blocks.len(), 4096 | 32768)
        || output.len() != blocks.len()
        || data.len() != blocks.len() / 2
    {
        return false;
    }
    let old = blocks.len() == 32768;
    for (i, (item, &block)) in output.iter_mut().zip(blocks).enumerate() {
        let (id, metadata) = if old {
            (i32::from(block as i8), data[i >> 1])
        } else if let Some(&high) = add.get(i >> 1) {
            (i32::from(block) | (nibble(high, i) << 8), data[i >> 2])
        } else {
            // Keep the upstream error lazy until this cell is accessed.
            *item = i32::MIN;
            continue;
        };
        *item = (id << 4) | nibble(metadata, i);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contiguous_indices_cross_words_and_stop_before_incomplete_values() {
        let mut output = [-1; 14];
        assert_eq!(contiguous(&[3_i64 << 60], 17, &mut output), 12);
        assert_eq!(&output[12..], &[-1, -1]);
        assert_eq!(contiguous(&[3_i64 << 60, 5], 17, &mut output), 14);
        assert_eq!(&output[12..], &[19, 2]);
    }

    #[test]
    fn legacy_id_sign_and_data_offsets_follow_the_chunk_format() {
        let ids = vec![255; 32768];
        let mut data = vec![0; 16384];
        data[..2].copy_from_slice(&[0x21, 0x43]);
        let mut values = vec![0; ids.len()];
        assert!(nibbles(&ids, &data, &[], &mut values));
        assert_eq!(&values[..4], &[-15, -14, -13, -12]);
        assert!(nibbles(
            &ids[..4096],
            &data[..2048],
            &[0x32, 0x54],
            &mut values[..4096]
        ));
        assert_eq!(&values[..5], &[0x2ff1, 0x3ff2, 0x4ff1, 0x5ff2, i32::MIN]);
        assert!(!nibbles(&ids[..4096], &[], &[], &mut values));
    }
}
