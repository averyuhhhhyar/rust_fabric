//! Value snapshots for a single section rebuild. The Java producer keeps the
//! publication ticket and any renderer-specific objects on the client thread.
use super::Lighting;

#[cfg(test)]
mod tests;

const EDGE: usize = 20;
const CELLS: usize = EDGE * EDGE * EDGE;
const COUNT: usize = 27;
// Native-order words. Bump the schema fingerprint along with this tag.
const MAGIC: i32 = 0x5246_4e01;

/// Capture status at one coordinate. A missing block volume does not imply
/// missing light. In particular, light may extend beyond the build height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionStatus {
    Unloaded,
    OutsideBuildHeight,
    /// Loaded with `hasOnlyAir()` set. This still has a biome grid.
    Air,
    Populated,
}

/// Values for a neighbor or the central section. Raw IDs are world-local.
#[derive(Debug)]
pub struct NeighborSection {
    pub status: SectionStatus,
    pub lighting: Lighting,
    biomes: Option<[i32; 64]>,
}

impl NeighborSection {
    /// Biome holder IDs indexed by quart X, then Z, then Y.
    pub fn biomes(&self) -> Option<&[i32; 64]> {
        self.biomes.as_ref()
    }

    fn read(words: &mut &[i32], sky: bool) -> Option<Self> {
        let (&tag, data) = words.split_first()?;
        *words = data;
        let status = match tag {
            0 => SectionStatus::Unloaded,
            1 => SectionStatus::OutsideBuildHeight,
            2 => SectionStatus::Air,
            3 => SectionStatus::Populated,
            _ => return None,
        };
        let biomes = if matches!(status, SectionStatus::Air | SectionStatus::Populated) {
            let (ids, rest) = words.split_first_chunk::<64>()?;
            if ids.iter().any(|&id| id < 0) {
                return None;
            }
            *words = rest;
            Some(*ids)
        } else {
            None
        };
        Some(Self {
            status,
            lighting: Lighting::read_planes(words, sky)?,
            biomes,
        })
    }
}

/// A complete 16³ center, a two-cell skirt (including edges and corners),
/// and 27 section records. Owned data can be sent to a worker. Publish the
/// result only through the matching Java ticket on the client thread.
#[derive(Debug)]
pub struct Neighborhood {
    center: [i32; 3],
    states: Box<[i32; CELLS]>,
    sections: Box<[NeighborSection; COUNT]>,
}

impl Neighborhood {
    /// Maximum native-order staging size, in 32-bit words.
    pub const MAX_WORDS: usize = 5 + CELLS + COUNT * (1 + 64 + 2 * (1 + 512));

    /// Decode the exact slice passed to the `SectionNeighborhood` receiver.
    /// No Java memory or references survive this call. Malformed frames fail
    /// as a whole, including frames with a truncated plane or trailing data.
    pub fn decode(words: &[i32]) -> Option<Self> {
        if !fabric_bindings::CLIENT_NEIGHBORHOOD {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[client.neighborhood]__");
        }
        let (&[MAGIC, x, y, z, flags], data) = words.split_first_chunk::<5>()? else {
            return None;
        };
        // Ensure a one-section halo cannot wrap through SectionPos.asLong.
        if !fits(x, 22) || !fits(y, 20) || !fits(z, 22) {
            return None;
        }
        let sky = match flags {
            0 => false,
            1 => true,
            _ => return None,
        };
        let (cells, mut rest) = data.split_at_checked(CELLS)?;
        let mut sections = Vec::with_capacity(COUNT);
        for index in 0..COUNT {
            let section = NeighborSection::read(&mut rest, sky)?;
            if !consistent(cells, index, section.biomes.is_some()) {
                return None;
            }
            sections.push(section);
        }
        if !rest.is_empty() {
            return None;
        }
        Some(Self {
            center: [x, y, z],
            states: Box::<[i32]>::from(cells).try_into().ok()?,
            sections: sections.into_boxed_slice().try_into().ok()?,
        })
    }

    /// Absolute section coordinates, in X/Y/Z order.
    pub fn center(&self) -> [i32; 3] {
        self.center
    }

    /// Block IDs ordered by X, then Z, then Y. Index 0 is at (-2, -2, -2)
    /// relative to the center section. Missing cells contain -1.
    pub fn states(&self) -> &[i32; CELLS] {
        &self.states
    }

    /// Relative block coordinates from -2 through 17 on all axes.
    pub fn state(&self, local: [i32; 3]) -> Option<i32> {
        let id = self.states[index(local, 2, EDGE)?];
        (id >= 0).then_some(id)
    }

    /// Section offsets from -1 through 1 on all axes. Zero is the center.
    pub fn section(&self, offset: [i32; 3]) -> Option<&NeighborSection> {
        self.sections.get(index(offset, 1, 3)?)
    }
}

fn fits(value: i32, bits: u8) -> bool {
    let half = 1 << (bits - 1);
    value > -half && value < half - 1
}

fn index([x, y, z]: [i32; 3], bias: i32, edge: usize) -> Option<usize> {
    let axis = |v: i32| {
        let i = usize::try_from(v.checked_add(bias)?).ok()?;
        (i < edge).then_some(i)
    };
    Some(axis(x)? + edge * (axis(z)? + edge * axis(y)?))
}

// Check one clipped box with contiguous runs along X. Never treat a sentinel
// or a stale ID from reused staging memory as a loaded block.
fn consistent(cells: &[i32], slot: usize, loaded: bool) -> bool {
    let range = |axis: usize| [0..2, 2..18, 18..20][axis].clone();
    let x = range(slot % 3);
    for y in range(slot / 9) {
        for z in range(slot / 3 % 3) {
            let row = (y * EDGE + z) * EDGE;
            let run = &cells[row + x.start..row + x.end];
            if run.iter().any(|&v| if loaded { v < 0 } else { v != -1 }) {
                return false;
            }
        }
    }
    true
}
