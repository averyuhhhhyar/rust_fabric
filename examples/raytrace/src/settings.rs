//! One atomic snapshot per frame. The UI cannot publish a partial update.
use std::sync::atomic::{AtomicU32, Ordering};

const OCCLUSION: u32 = 1 << 1;
const GLASS: u32 = 1 << 2;
const WATER: u32 = 1 << 3;
const DEMO: u32 = 1 << 5;
const ENABLED: u32 = 1 << 6;
const LOCAL_LIGHTS: u32 = 1 << 7;
const EFFECTS: u32 = (DEMO - 1) | LOCAL_LIGHTS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quality {
    pub rays: u32,
    pub bounces: u32,
    pub flags: u32,
    pub scale: u32,
}

impl Quality {
    pub const DEFAULT: Self = Self {
        rays: 4,
        bounces: 2,
        flags: ENABLED | EFFECTS,
        scale: 2,
    };

    fn decode(bits: u32) -> Self {
        let rays = bits & 0xff;
        Self {
            rays: if matches!(rays, 1 | 2 | 4 | 8 | 16) {
                rays
            } else {
                Self::DEFAULT.rays
            },
            bounces: ((bits >> 8) & 0xff).min(8),
            flags: (bits >> 16) & (ENABLED | DEMO | EFFECTS),
            scale: (bits >> 24).clamp(1, 3),
        }
    }

    pub fn publish(self) {
        ACTIVE.store(self.pack(), Ordering::Relaxed);
    }

    pub fn read() -> Self {
        Self::decode(ACTIVE.load(Ordering::Relaxed))
    }

    const fn pack(self) -> u32 {
        self.rays | (self.bounces << 8) | (self.flags << 16) | (self.scale << 24)
    }

    fn enabled(self) -> bool {
        self.flags & ENABLED != 0
    }

    pub fn ambient_occlusion(self) -> bool {
        self.enabled() && self.flags & OCCLUSION != 0
    }

    pub fn world_lighting(self) -> bool {
        // Glass and water still filter light from other effects at zero bounces.
        let effects = if self.bounces == 0 {
            EFFECTS & !(GLASS | WATER)
        } else {
            EFFECTS
        };
        self.enabled() && self.flags & effects != 0
    }

    pub fn show_demo(self) -> bool {
        self.enabled() && self.flags & DEMO != 0
    }

    pub fn constants(self) -> [u8; 8] {
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&self.rays.to_ne_bytes());
        bytes[4..].copy_from_slice(&self.bounces.to_ne_bytes());
        bytes
    }
}

static ACTIVE: AtomicU32 = AtomicU32::new(Quality::DEFAULT.pack());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_bounces_skip_optics_without_disabling_other_passes() {
        for material in [GLASS, WATER, GLASS | WATER] {
            let mut quality = Quality {
                flags: ENABLED | material,
                bounces: 0,
                ..Quality::DEFAULT
            };
            assert!(!quality.world_lighting());
            quality.flags |= DEMO;
            assert!(quality.show_demo());
            assert!(!quality.world_lighting());
            quality.flags |= LOCAL_LIGHTS;
            assert!(quality.world_lighting());
            quality.flags &= !LOCAL_LIGHTS;
            quality.bounces = 1;
            assert!(quality.world_lighting());
            quality.flags &= !ENABLED;
            assert!(!quality.world_lighting());
            assert!(!quality.show_demo());
        }
    }

    #[test]
    fn quality_is_always_bounded_and_round_trips() {
        for byte in 0..=255 {
            let q = Quality::decode(byte * 0x01010101);
            assert!(matches!(q.rays, 1 | 2 | 4 | 8 | 16));
            assert!(q.bounces <= 8);
            assert!((1..=3).contains(&q.scale));
            assert_eq!(Quality::decode(q.pack()), q);
        }
        assert_eq!(Quality::decode(Quality::DEFAULT.pack()), Quality::DEFAULT);
    }
}
