//! The tags match SectionRead.light. The payload is independent of Minecraft's
//! mutable DataLayer, including when the source was lazily initialized.
use std::sync::Arc;

/// A 16³ layer, packed low nibble first. Missing and uniform layers allocate
/// nothing. Absence is distinct from a present layer containing zeroes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LightPlane {
    Absent,
    Uniform(u8),
    Dense(Arc<[u8; 2048]>),
}

impl LightPlane {
    /// Sample the same local index as a section cell. Returns None for an
    /// absent plane or an index outside the section.
    pub fn get(&self, index: usize) -> Option<u8> {
        if index >= 4096 {
            return None;
        }
        match self {
            Self::Absent => None,
            Self::Uniform(value) => Some(*value),
            Self::Dense(bytes) => Some((bytes[index / 2] >> ((index & 1) * 4)) & 15),
        }
    }

    fn read(words: &mut &[i32]) -> Option<Self> {
        let (&tag, tail) = words.split_first()?;
        *words = tail;
        match tag {
            -1 => Some(Self::Absent),
            0..=15 => Some(Self::Uniform(tag as u8)),
            16 => {
                let (raw, rest) = tail.split_at_checked(512)?;
                *words = rest;
                // The FFM argument is a native-order i32 slice. The dense
                // payload is raw bytes, even on a big-endian JVM.
                let mut data = Arc::new([0; 2048]);
                let dst = Arc::get_mut(&mut data)?.as_chunks_mut::<4>().0;
                for (chunk, word) in dst.iter_mut().zip(raw) {
                    *chunk = word.to_ne_bytes();
                }
                Some(Self::Dense(data))
            }
            _ => None,
        }
    }
}

/// Raw layers at capture time. Missing sky data in a dimension with skylight
/// can require sampling a layer above this one. These are stored nibbles,
/// independent of time of day, weather and the renderer's darkness adjustment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lighting {
    pub has_skylight: bool,
    pub block: LightPlane,
    pub sky: LightPlane,
}

impl Lighting {
    pub(super) fn read(words: &mut &[i32]) -> Option<Self> {
        let (&dimension, mut rest) = words.split_first()?;
        let has_skylight = match dimension {
            0 => false,
            1 => true,
            _ => return None,
        };
        let result = Self::read_planes(&mut rest, has_skylight)?;
        *words = rest;
        Some(result)
    }

    pub(super) fn read_planes(words: &mut &[i32], has_skylight: bool) -> Option<Self> {
        let mut rest = *words;
        let block = LightPlane::read(&mut rest)?;
        let sky = LightPlane::read(&mut rest)?;
        if !has_skylight && sky != LightPlane::Absent {
            return None;
        }
        *words = rest;
        Some(Self {
            has_skylight,
            block,
            sky,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_planes_keep_x_fastest_nibbles_and_own_their_bytes() {
        fn value(i: usize) -> u8 {
            ((i ^ (i >> 4) ^ (i >> 8)) & 15) as u8
        }
        let mut input = vec![1, 16];
        for w in 0..512 {
            input.push(i32::from_ne_bytes(std::array::from_fn(|j| {
                let even = 8 * w + 2 * j;
                value(even) | (value(even + 1) << 4)
            })));
        }
        input.extend([16]);
        input.extend([i32::from_ne_bytes([0x8f; 4]); 512]);
        for end in 0..input.len() {
            let mut words = &input[..end];
            assert!(Lighting::read(&mut words).is_none());
            assert_eq!(words.len(), end);
        }
        input.push(123);
        let mut words = input.as_slice();
        let light = Lighting::read(&mut words).unwrap();
        assert_eq!(words, &[123]);
        drop(input);
        std::thread::spawn(move || {
            for i in 0..4096 {
                assert_eq!(light.block.get(i), Some(value(i)));
                assert_eq!(light.sky.get(i), Some(if i & 1 == 0 { 15 } else { 8 }));
            }
            assert_eq!(light.sky.get(4096), None);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn zero_absent_and_no_sky_are_distinguishable() {
        for n in 0..=15 {
            let data = [1, n, -1];
            let light = Lighting::read(&mut &data[..]).unwrap();
            assert!(light.has_skylight);
            assert_eq!(light.block.get(4095), Some(n as u8));
            assert_eq!(light.block.get(4096), None);
            assert_eq!(light.sky.get(0), None);
        }
        let none = Lighting::read(&mut &[0, -1, -1][..]).unwrap();
        assert!(!none.has_skylight);
        for bad in [[2, -1, -1], [0, 0, 1], [0, -2, -1], [1, 17, -1], [1, 0, 17]] {
            assert!(Lighting::read(&mut &bad[..]).is_none());
        }
    }
}
