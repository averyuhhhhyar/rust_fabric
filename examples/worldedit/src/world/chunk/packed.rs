// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit's public PackedIntArrayReader is defined by the *word count*.
//! Keep it separate from restore's palette-aware Minecraft disk codec.

const CELLS: i32 = 4096;

struct Layout {
    bits: i32,
    slots: i32,
    expected: i32,
}

impl Layout {
    fn new(words: i32) -> Option<Self> {
        let bits = words.wrapping_mul(64) / CELLS;
        let slots = 64_i32.checked_div(bits)?;
        let expected = if slots > 0 {
            (CELLS - 1) / slots + 1
        } else {
            -1
        };
        Some(Self {
            bits,
            slots,
            expected,
        })
    }

    fn readable(words: i32) -> Option<Self> {
        // One slot per word hits the signed -1 factor in the reference
        // reader, so *any* nonempty read fails before shifting by 64.
        Self::new(words).filter(|s| s.expected == words && s.slots > 1)
    }

    fn value(&self, word: i64, slot: i32) -> i32 {
        ((word >> (self.bits * slot)) & ((1_i64 << self.bits) - 1)) as i32
    }
}

/// High i32 is the expected length. Low i32 is the signed slot count.
/// Zero denotes a division by zero when constructing the JVM object.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PackedSections", abi = "panama")]
fn layout(words: i32) -> i64 {
    Layout::new(words).map_or(0, |shape| {
        (i64::from(shape.expected) << 32) | i64::from(shape.slots as u32)
    })
}

/// Scalar access observes the current JVM word, including edits after construction.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PackedSections", abi = "panama")]
fn element(words: i32, word: i64, index: i32) -> i32 {
    let Some(shape) = Layout::readable(words) else {
        return 0;
    };
    shape.value(word, index.rem_euclid(shape.slots))
}

/// Section initialization uses one bulk decode for all block indices.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PackedSections", abi = "panama")]
fn expand(words: &[i64], indices: &mut [i32]) -> bool {
    if words.len() > CELLS as usize || indices.len() > CELLS as usize {
        return false;
    }
    let Some(shape) = Layout::readable(words.len() as i32) else {
        return false;
    };
    for (&word, group) in words.iter().zip(indices.chunks_mut(shape.slots as usize)) {
        for (slot, out) in group.iter_mut().enumerate() {
            *out = shape.value(word, slot as i32);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_word_factor_matches_direct_slots_at_every_index() {
        let mut valid = 0;
        for count in 0..=CELLS {
            let Some(shape) = Layout::readable(count) else {
                continue;
            };
            valid += 1;
            let data = vec![0x7e04_2ac0_9871_0db3; count as usize];
            let mut actual = [0; CELLS as usize];
            assert!(expand(&data, &mut actual));
            let factor = i64::from(u32::MAX) / i64::from(shape.slots);
            for i in 0..CELLS {
                let source = (((i64::from(i) + 1) * factor) >> 32) as i32;
                assert_eq!(source, i / shape.slots);
                let word = data[source as usize];
                assert_eq!(actual[i as usize], element(count, word, i));
            }
        }
        assert_eq!(valid, 14);
    }

    #[test]
    fn malformed_layouts_reject_before_writing() {
        assert_eq!(layout(0), 0);
        assert_eq!(layout(65) >> 32, 64);
        assert_eq!(layout(4096) as i32, 1);
        assert_eq!(layout(4160) as i32, 0);
        let mut indices = [-123; 3];
        for count in [0, 65, 4096, 4160] {
            assert!(!expand(&vec![0; count], &mut indices));
            assert_eq!(indices, [-123; 3]);
        }
        assert!(expand(&[-1; 820], &mut indices));
        assert_eq!(indices, [4095; 3]);
        assert!(expand(&[-1; 2048], &mut indices));
        assert_eq!(indices, [-1; 3]);
    }
}
