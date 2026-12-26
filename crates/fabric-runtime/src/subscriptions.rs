//! The test model instantiates this same code with Loom's atomic types.
use super::{AtomicI32, AtomicU32, Ordering};

pub(super) struct Subscriptions {
    pub words: [AtomicU32; 8],
    pub revision: AtomicI32,
}

impl Subscriptions {
    pub fn insert(&self, id: i32) {
        let id = id as usize;
        let Some(word) = self.words.get(id / 32) else {
            return;
        };
        let bit = 1u32 << (id % 32);
        // Publishing the revision last lets the JVM skip reading all eight
        // words when no registrations have been added since the last event.
        if word.fetch_or(bit, Ordering::AcqRel) & bit == 0 {
            self.revision.fetch_add(1, Ordering::Release);
        }
    }

    pub fn revision(&self) -> i32 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn word(&self, index: usize) -> i32 {
        self.words
            .get(index)
            .map_or(0, |word| word.load(Ordering::Acquire) as i32)
    }
}
