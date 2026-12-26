//! Standalone operations over immutable X-Z-Y snapshots. No live Java state.
use fabric::__private::contain_unwind;
use std::slice;

const REPLACE: i32 = 0;
const REMAP: i32 = 1;
const COMPACT: i32 = 2;
const MATCH: i32 = 7_001;
const NEW: i32 = 4_113;
const MAX_WORDS: i32 = 64 * 64 * 64;

struct Section<'a> {
    states: &'a [i32],
    palette: &'a [i32],
    width: usize,
    depth: usize,
}

impl Section<'_> {
    fn emit(&self, index: usize, out: &mut [i32]) {
        let plane = index / self.width;
        out[..4].copy_from_slice(&[
            (index % self.width) as i32 - 1234,
            (plane / self.depth) as i32 - 63,
            (plane % self.depth) as i32 + 3210,
            NEW,
        ]);
    }

    fn scalar(&self, op: i32, start: usize, out: &mut [i32]) -> usize {
        let input = &self.states[start..];
        let mut count = 0;
        match op {
            REPLACE => {
                for (target, &raw) in out.iter_mut().zip(input) {
                    *target = if raw == MATCH { NEW } else { raw };
                }
                count = input.len();
            }
            REMAP => {
                for (target, &raw) in out.iter_mut().zip(input) {
                    *target = self.palette.get(raw as usize).copied().unwrap_or(-1);
                }
                count = input.len();
            }
            COMPACT => {
                for (i, &raw) in input.iter().enumerate() {
                    if raw == MATCH {
                        self.emit(start + i, &mut out[count..]);
                        count += 4;
                    }
                }
            }
            _ => unreachable!(),
        }
        count
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn vector(&self, op: i32, out: &mut [i32]) -> usize {
        use std::arch::x86_64::*;
        let from = _mm256_set1_epi32(MATCH);
        let to = _mm256_set1_epi32(NEW);
        let absent = _mm256_set1_epi32(-1);
        let limit = _mm256_set1_epi32(self.palette.len() as i32);
        let end = self.states.len() & !7;
        let mut count = 0;
        for index in (0..end).step_by(8) {
            // SAFETY: every full iteration has eight readable 32-bit lanes.
            let states = unsafe { _mm256_loadu_si256(self.states.as_ptr().add(index).cast()) };
            let result = match op {
                REPLACE => _mm256_blendv_epi8(states, to, _mm256_cmpeq_epi32(states, from)),
                REMAP => {
                    let valid = _mm256_and_si256(
                        _mm256_cmpgt_epi32(states, absent),
                        _mm256_cmpgt_epi32(limit, states),
                    );
                    let ids = _mm256_and_si256(valid, states);
                    // SAFETY: every invalid index becomes zero, and the
                    // palette is nonempty. All remaining indices are in range.
                    let mapped = unsafe { _mm256_i32gather_epi32::<4>(self.palette.as_ptr(), ids) };
                    _mm256_blendv_epi8(absent, mapped, valid)
                }
                COMPACT => {
                    let equal = _mm256_cmpeq_epi32(states, from);
                    let mut bits = _mm256_movemask_ps(_mm256_castsi256_ps(equal)) as u32;
                    while bits != 0 {
                        let offset = bits.trailing_zeros() as usize;
                        self.emit(index + offset, &mut out[count..]);
                        bits &= bits - 1;
                        count += 4;
                    }
                    continue;
                }
                _ => unreachable!(),
            };
            // SAFETY: non-compacting modes produce one word per input and
            // the caller supplied at least states.len() writable elements.
            unsafe { _mm256_storeu_si256(out.as_mut_ptr().add(count).cast(), result) };
            count += 8;
        }
        count + self.scalar(op, end, &mut out[count..])
    }

    fn run(&self, op: i32, vector: bool, out: &mut [i32]) -> i32 {
        if self.palette.is_empty()
            || self.palette.len() > MAX_WORDS as usize
            || self.states.len() > MAX_WORDS as usize
            || !matches!(op, REPLACE | REMAP | COMPACT)
            || out.len() < self.states.len() * if op == COMPACT { 4 } else { 1 }
        {
            return -1;
        }
        if !vector {
            return self.scalar(op, 0, out) as i32;
        }
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("avx2") {
            // SAFETY: the runtime check establishes AVX2 support. The
            // size and palette checks above cover all gather and store lanes.
            return unsafe { self.vector(op, out) } as i32;
        }
        -1
    }
}

// SAFETY: a benchmark-only capability query, with no input or borrowed data.
#[unsafe(no_mangle)]
pub extern "C" fn bench_avx2() -> i32 {
    #[cfg(target_arch = "x86_64")]
    return i32::from(std::is_x86_feature_detected!("avx2"));
    #[cfg(not(target_arch = "x86_64"))]
    0
}

/// # Safety
/// The private benchmark provides aligned initialized i32 arrays of the
/// indicated lengths. The output must be exclusive and disjoint from both
/// inputs, and all three ranges must remain live until this downcall returns.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn bench_sections(
    input: *const i32,
    length: i32,
    palette: *const i32,
    entries: i32,
    output: *mut i32,
    capacity: i32,
    width: i32,
    depth: i32,
    op: i32,
    vector: i32,
) -> i32 {
    if input.is_null()
        || output.is_null()
        || palette.is_null()
        || !input.is_aligned()
        || !output.is_aligned()
        || !palette.is_aligned()
        || !(1..=MAX_WORDS).contains(&length)
        || !(1..=MAX_WORDS).contains(&entries)
        || !(1..=MAX_WORDS * 4).contains(&capacity)
        || !(1..=64).contains(&width)
        || !(1..=64).contains(&depth)
        || length % (width * depth) != 0
        || !matches!(vector, 0 | 1)
    {
        return -1;
    }
    contain_unwind(|| {
        // SAFETY: the private caller lends these three ranges for one
        // synchronous call. No data or reference is retained by Rust.
        let (states, palette, target) = unsafe {
            (
                slice::from_raw_parts(input, length as usize),
                slice::from_raw_parts(palette, entries as usize),
                slice::from_raw_parts_mut(output, capacity as usize),
            )
        };
        Section {
            states,
            palette,
            width: width as usize,
            depth: depth as usize,
        }
        .run(op, vector == 1, target)
    })
    .unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_and_compaction_cover_unaligned_tails() {
        let palette = [1, -1, 98, 7, 23, -1, 44];
        for n in 1..=65 {
            let mut states = vec![MATCH; n + 1];
            for i in (1..=n).step_by(2) {
                states[i] = [-1, i32::MIN, i32::MAX, 0, 2, 7, 6, NEW][(i / 2) % 8];
            }
            let section = Section {
                states: &states[1..],
                palette: &palette,
                width: 3,
                depth: 2,
            };
            for op in [REPLACE, REMAP, COMPACT] {
                let mut expected = vec![-55; n * 4 + 3];
                let len = section.run(op, false, &mut expected[1..]);
                assert!(len >= 0);
                if bench_avx2() != 0 {
                    let mut actual = vec![-55; n * 4 + 3];
                    assert_eq!(section.run(op, true, &mut actual[1..]), len);
                    assert_eq!(expected, actual);
                }
            }
            assert_eq!(section.run(COMPACT, false, &mut vec![0; n * 4 - 1]), -1);
        }
    }
}
