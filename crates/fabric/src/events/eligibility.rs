//! Per-mod registration order shared by local, ordinary and async listeners.
//! Only filtered event types publish a table. Java observes a read-only count
//! and requests a fresh copy of the group numbers only after registration.
use super::Key;
use fabric_runtime::{
    EnvUnowned, JObject,
    jni::{
        Env,
        errors::{Error, Result, ThrowRuntimeExAndDefault},
        objects::{JIntArray, JLongArray},
    },
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    sync::{
        PoisonError, RwLock,
        atomic::{AtomicI32, Ordering},
    },
};

/// Matches the runtime's eight 32-bit subscription words.
const EVENTS: usize = 256;
// Counts, completed-work signals, then one fixed-width bitset for each
// event with an admission policy. Verify the layout at compile time, so a
// slot cannot spill into the next event if the generator changes its stride.
const WORDS: usize = fabric_bindings::PUBLICATION_WORDS;
const ADMISSION_WORDS: usize = 32;
const _: () = {
    let mut next = 2 * EVENTS;
    let mut event = 0;
    while event < EVENTS {
        if let Some(base) = fabric_bindings::admission_words(event as i32) {
            assert!(base == next);
            next += ADMISSION_WORDS;
        }
        event += 1;
    }
    assert!(next == WORDS);
};
struct Registrations {
    counts: [AtomicI32; WORDS],
    groups: RwLock<BTreeMap<i32, Vec<i32>>>,
}
static PUBLISHED: Registrations = Registrations::new();

impl Registrations {
    const fn new() -> Self {
        Self {
            counts: [const { AtomicI32::new(0) }; WORDS],
            groups: RwLock::new(BTreeMap::new()),
        }
    }

    fn insert<R>(&self, event: i32, group: i32, add: impl FnOnce(usize) -> R) -> R {
        let count = &self.counts[event as usize];
        let mut groups = self.groups.write().unwrap_or_else(PoisonError::into_inner);
        let event_groups = groups.entry(event).or_default();
        let next = i32::try_from(event_groups.len() + 1).expect("too many Fabric listeners");
        // Reserve before changing the callback registry. The slot is visible
        // to Rust first and cannot match an already computed Java mask.
        event_groups.reserve(1);
        let result = add(event_groups.len());
        event_groups.push(group);
        count.store(next, Ordering::Release);
        result
    }

    fn snapshot(&self, event: i32) -> Result<Vec<i32>> {
        self.groups
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&event)
            .cloned()
            .ok_or(Error::WrongObjectType)
    }
}

#[cfg(any(feature = "parallel", feature = "async"))]
pub(crate) fn signal(event: i32, ready: bool) {
    let delta = if ready { 1 } else { -1 };
    PUBLISHED.counts[EVENTS + event as usize].fetch_add(delta, Ordering::Release);
}

#[cfg(all(test, feature = "parallel"))]
pub(crate) fn ready_count(event: i32) -> i32 {
    PUBLISHED.counts[EVENTS + event as usize].load(Ordering::Acquire)
}

/// The native library outlives its loading class. Java restricts this address
/// to a private read-only segment of exactly WORDS native-order 32-bit words.
/// Only the publication counters are shared. The actual group list is copied
/// under the Rust read lock so an older observation can only defer a refresh.
#[doc(hidden)]
pub fn counts() -> i64 {
    PUBLISHED.counts.as_ptr().expose_provenance() as i64
}

#[doc(hidden)]
pub fn groups<'local>(mut unowned: EnvUnowned<'local>, event: i32) -> JIntArray<'local> {
    unowned
        .with_env(|env| -> Result<_> {
            let snapshot = PUBLISHED.snapshot(event)?;
            let array = JIntArray::new(env, snapshot.len())?;
            array.set_region(env, 0, &snapshot)?;
            Ok(array)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[derive(Clone)]
pub(super) struct Registered<T> {
    pub slot: usize,
    pub callback: T,
}

pub(super) fn publish<T, R>(key: Key, callback: T, insert: impl FnOnce(Registered<T>) -> R) -> R {
    key.track();
    let add = |slot| insert(Registered { slot, callback });
    let result = if fabric_bindings::event_mask(key.id).is_some() {
        PUBLISHED.insert(key.id, key.group, add)
    } else {
        add(0)
    };
    fabric_runtime::subscribe(key.id);
    result
}

/// One saturated bit per installed listener. Use the same aligned release
/// publication and class lifetime as counts. Java may omit work when it sees a
/// busy bit, but Rust always checks capacity again before accepting the input.
#[cfg(feature = "async")]
#[derive(Clone, Copy)]
pub(crate) struct Busy(Option<(&'static AtomicI32, i32)>);

#[cfg(feature = "async")]
impl Busy {
    pub(super) fn for_slot(event: i32, slot: usize, enabled: bool) -> Self {
        Self::at(
            &PUBLISHED.counts,
            fabric_bindings::admission_words(event).filter(|_| enabled),
            slot,
        )
    }

    fn at(words: &'static [AtomicI32], base: Option<usize>, slot: usize) -> Self {
        let Some(base) = base.filter(|_| slot / 32 < ADMISSION_WORDS) else {
            // An unfiltered build or a slot past the bitset uses Rust alone.
            return Self(None);
        };
        Self(Some((&words[base + slot / 32], 1_i32 << (slot % 32))))
    }

    pub(crate) fn set(self, full: bool) {
        if let Some((word, bit)) = self.0 {
            if full {
                word.fetch_or(bit, Ordering::Release);
            } else {
                word.fetch_and(!bit, Ordering::Release);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn test_lane(word: &'static AtomicI32) -> Self {
        Self(Some((word, 1)))
    }
}

#[cfg(all(test, feature = "async"))]
#[test]
fn wide_busy_masks_do_not_alias_adjacent_events() {
    static WORDS: [AtomicI32; 64] = [const { AtomicI32::new(0) }; 64];
    let busy = |event: usize, slot: usize| Busy::at(&WORDS, Some(event * ADMISSION_WORDS), slot);
    let load = || {
        WORDS
            .each_ref()
            .map(|word| word.load(Ordering::Acquire) as u32)
    };
    for slot in [0, 31, 32, 63, 64, 65, 1023, 1024, usize::MAX] {
        busy(0, slot).set(true);
    }
    busy(1, 31).set(true);
    busy(1, 32).set(true);
    let mut expected = [0; 64];
    expected[..3].copy_from_slice(&[0x8000_0001, 0x8000_0001, 3]);
    expected[31] = 0x8000_0000;
    expected[32] = 0x8000_0000;
    expected[33] = 1;
    assert_eq!(load(), expected);
    busy(0, 31).set(false);
    busy(0, 32).set(false);
    busy(0, 64).set(false);
    expected[..3].copy_from_slice(&[1, 0x8000_0000, 2]);
    assert_eq!(load(), expected);
    std::thread::scope(|scope| {
        for lane in 0..8 {
            scope.spawn(move || {
                for slot in (lane..1024).step_by(8) {
                    let bit = busy(0, slot);
                    for _ in 0..256 {
                        bit.set(true);
                        bit.set(false);
                    }
                    bit.set(slot % 2 == 0);
                }
            });
        }
    });
    expected[..32].fill(0x5555_5555);
    assert_eq!(load(), expected);
}

thread_local! {
    // Moving the scratch space out before dispatch makes nested calls safe.
    static SPARE: Cell<Vec<i64>> = const { Cell::new(Vec::new()) };
}

/// Snapshot before invoking a callback. Nested Java events may immediately
/// reuse their own mask storage, including when a callback fails or panics.
pub(super) struct Eligible {
    first: u64,
    tail: Vec<i64>,
}

impl Eligible {
    pub(super) fn capture<'local>(
        env: &mut Env<'local>,
        event: i32,
        inputs: &mut [JObject<'local>; 6],
        scalars: &[i64; 4],
    ) -> Result<Self> {
        let Some((object, scalar)) = fabric_bindings::event_mask(event) else {
            return Ok(Self {
                first: u64::MAX,
                tail: Vec::new(),
            });
        };
        let mut mask = Self {
            first: scalars[scalar] as u64,
            tail: Vec::new(),
        };
        if !inputs[object].is_null() {
            let value = std::mem::replace(&mut inputs[object], JObject::null());
            let array = env.cast_local::<JLongArray>(value)?;
            let len = array.len(env)?;
            let count = PUBLISHED.counts[event as usize].load(Ordering::Acquire) as usize;
            if len > count.saturating_sub(64).div_ceil(64) {
                return Err(Error::WrongObjectType);
            }
            mask.tail = SPARE.take();
            mask.tail.resize(len, 0);
            array.get_region(env, 0, &mut mask.tail)?;
        }
        Ok(mask)
    }

    #[inline]
    pub(super) fn contains(&self, slot: usize) -> bool {
        if slot < 64 {
            self.first & (1 << slot) != 0
        } else {
            self.tail
                .get(slot / 64 - 1)
                .is_some_and(|word| word & (1 << (slot % 64)) != 0)
        }
    }
}

impl Drop for Eligible {
    fn drop(&mut self) {
        // Keep at most 8 KiB per calling thread (65,600 listener slots).
        if !self.tail.is_empty() && self.tail.capacity() <= 1024 {
            SPARE.set(std::mem::take(&mut self.tail));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn appending_a_registration_never_sets_a_bit_in_a_previous_selection() {
        let selected = [0, 3, 63, 64, 66, 127, 128, 255, 1023];
        let mut mask = Eligible {
            first: 0,
            tail: vec![0; 15],
        };
        for index in selected {
            if index < 64 {
                mask.first |= 1 << index;
            } else {
                mask.tail[index / 64 - 1] |= 1 << (index % 64);
            }
        }
        for index in 0..2048 {
            assert_eq!(mask.contains(index), selected.contains(&index));
        }
    }

    #[test]
    fn concurrent_registrations_publish_in_actual_callback_order() {
        let table = Registrations::new();
        let callbacks = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for group in 0..8 {
                let table = &table;
                let callbacks = &callbacks;
                scope.spawn(move || {
                    for _ in 0..128 {
                        table.insert(38, group, |slot| {
                            let mut callbacks = callbacks.lock().unwrap();
                            assert_eq!(slot, callbacks.len());
                            callbacks.push(group);
                        });
                        let published = table.counts[38].load(Ordering::Acquire);
                        let groups = table.snapshot(38).unwrap();
                        let callbacks = callbacks.lock().unwrap();
                        assert!(groups.len() >= published as usize);
                        assert_eq!(&callbacks[..groups.len()], &groups);
                    }
                });
            }
        });
        assert_eq!(table.counts[38].load(Ordering::Acquire), 1024);
        assert_eq!(table.counts[37].load(Ordering::Acquire), 0);
    }

    #[test]
    fn nested_masks_keep_their_own_storage() {
        let outer = Eligible {
            first: 0,
            tail: vec![1],
        };
        {
            let inner = Eligible {
                first: 1,
                tail: vec![2],
            };
            assert!(inner.contains(65));
            assert!(!inner.contains(64));
        }
        assert!(outer.contains(64));
        assert!(!outer.contains(65));
    }
}
