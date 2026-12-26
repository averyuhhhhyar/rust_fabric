//! One atomic snapshot per frame. No locks or partial UI updates.
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quality {
    pub rays: u32,
    pub bounces: u32,
}

impl Quality {
    pub const DEFAULT: Self = Self {
        rays: 4,
        bounces: 2,
    };

    pub fn read() -> Self {
        let bits = ACTIVE.load(Ordering::Relaxed);
        Self {
            rays: bits & 0xff,
            bounces: (bits >> 8) & 0xff,
        }
    }

    const fn pack(self) -> u32 {
        self.rays | (self.bounces << 8)
    }

    pub fn constants(self) -> [u8; 8] {
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&self.rays.to_ne_bytes());
        bytes[4..].copy_from_slice(&self.bounces.to_ne_bytes());
        bytes
    }
}

static ACTIVE: AtomicU32 = AtomicU32::new(Quality::DEFAULT.pack());
