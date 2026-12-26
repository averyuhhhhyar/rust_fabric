// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit's own EventBus, distinct from Fabric's game callbacks.
//! The Java adapter owns the method handles and passes opaque identities
//! scoped to this bus. It resolves the class hierarchy and invokes the
//! returned handlers on the posting thread, isolating exceptions there.
//! No lock or Java reference survives in a dispatch snapshot.
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, RwLock},
};

/// EventHandler.Priority in Java declaration order.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum Priority {
    VeryEarly,
    Early,
    #[default]
    Normal,
    Late,
    VeryLate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Subscription {
    pub event_type: i64,
    pub handler: i64,
    pub priority: Priority,
}

type Handlers = Arc<Vec<Subscription>>;
type Registry = HashMap<i64, Handlers>;

#[derive(Default)]
pub struct EventBus {
    by_type: RwLock<Registry>,
}

#[derive(Clone, Default)]
pub struct Snapshot(Option<Handlers>);

impl Snapshot {
    /// One ID per matching event type. The same method may be subscribed
    /// to more than one type in the supplied hierarchy.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = i64> + DoubleEndedIterator + '_ {
        self.0
            .as_deref()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|s| s.handler)
    }
}

fn insert(registry: &mut Registry, subscription: Subscription) -> bool {
    let handlers = registry.entry(subscription.event_type).or_default();
    if handlers.iter().any(|s| s.handler == subscription.handler) {
        return false;
    }
    let index = handlers.partition_point(|s| s.priority <= subscription.priority);
    Arc::make_mut(handlers).insert(index, subscription);
    true
}

fn remove(registry: &mut Registry, event_type: i64, handler: i64) -> bool {
    let Some(entries) = registry.get_mut(&event_type) else {
        return false;
    };
    let Some(index) = entries.iter().position(|s| s.handler == handler) else {
        return false;
    };
    if entries.len() == 1 {
        registry.remove(&event_type);
    } else {
        Arc::make_mut(entries).remove(index);
    }
    true
}

impl EventBus {
    /// Duplicate event/handler pairs retain the first priority and position.
    pub fn subscribe(&self, subscription: Subscription) -> bool {
        self.subscribe_all(&[subscription]) != 0
    }

    /// Publish all of an object's annotated methods in one write.
    pub fn subscribe_all(&self, subscriptions: &[Subscription]) -> usize {
        let mut registry = self.by_type.write().unwrap_or_else(|e| e.into_inner());
        subscriptions
            .iter()
            .filter(|&&s| insert(&mut registry, s))
            .count()
    }

    pub fn unsubscribe(&self, event_type: i64, handler: i64) -> bool {
        self.unsubscribe_all(&[(event_type, handler)]) != 0
    }

    /// Each pair is (event type, handler). Missing pairs have no effect.
    pub fn unsubscribe_all(&self, pairs: &[(i64, i64)]) -> usize {
        let mut registry = self.by_type.write().unwrap_or_else(|e| e.into_inner());
        pairs
            .iter()
            .filter(|&&(ty, id)| remove(&mut registry, ty, id))
            .count()
    }

    /// Capture the dispatch list before invoking any callbacks. Nested posts
    /// observe the latest registration, while the outer list remains valid.
    /// Ties respect hierarchy order and then registration order within a type.
    pub fn snapshot(&self, types: &[i64]) -> Snapshot {
        if types.is_empty() {
            return Snapshot::default();
        }
        let registry = self.by_type.read().unwrap_or_else(|e| e.into_inner());
        if let [ty] = types {
            return Snapshot(registry.get(ty).cloned());
        }
        let mut seen = HashSet::new();
        let mut groups = Vec::new();
        for ty in types {
            if let Some(group) = registry.get(ty)
                && seen.insert(ty)
            {
                groups.push(Arc::clone(group));
            }
        }
        drop(registry);
        if groups.len() < 2 {
            return Snapshot(groups.pop());
        }
        let mut rows = Vec::with_capacity(groups.iter().map(|group| group.len()).sum());
        for group in groups {
            rows.extend_from_slice(&group);
        }
        rows.sort_by_key(|handler| handler.priority);
        Snapshot(Some(Arc::new(rows)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    fn sub(event_type: i64, handler: i64, priority: Priority) -> Subscription {
        Subscription {
            event_type,
            handler,
            priority,
        }
    }

    #[test]
    fn hierarchy_merges_priorities_and_keeps_duplicate_registrations_idempotent() {
        let bus = EventBus::default();
        assert_eq!(bus.snapshot(&[]).iter().len(), 0);
        assert_eq!(
            bus.subscribe_all(&[
                sub(1, 11, Priority::VeryLate),
                sub(1, 12, Priority::Normal),
                sub(1, 13, Priority::Normal),
                sub(1, 12, Priority::VeryEarly),
                sub(2, 21, Priority::Early),
                sub(2, 22, Priority::Late),
                sub(3, 31, Priority::VeryEarly),
                sub(3, 12, Priority::Normal),
            ]),
            7
        );
        assert!(
            bus.snapshot(&[1, 3, 1, 2, 4])
                .iter()
                .eq([31, 21, 12, 13, 12, 22, 11])
        );
        assert!(bus.snapshot(&[3, 1]).iter().eq([31, 12, 12, 13, 11]));
        assert_eq!(bus.unsubscribe_all(&[(1, 12), (1, 12), (7, 3)]), 1);
        assert!(bus.snapshot(&[1, 3]).iter().eq([31, 13, 12, 11]));
    }

    #[test]
    fn reentrant_post_observes_new_handlers_without_rewriting_outer_dispatch() {
        let bus = EventBus::default();
        for id in [1, 2] {
            assert!(bus.subscribe(sub(7, id, Priority::Normal)));
        }
        let mut posted = Vec::new();
        for id in bus.snapshot(&[7]).iter() {
            posted.push(id);
            if id == 1 {
                assert!(bus.unsubscribe(7, 2));
                assert!(bus.subscribe(sub(7, 3, Priority::Normal)));
                posted.extend(bus.snapshot(&[7]).iter());
            }
        }
        assert_eq!(posted, [1, 1, 3, 2]);
        assert!(!bus.unsubscribe(7, 2));
        assert!(bus.unsubscribe(7, 1));
        assert!(bus.unsubscribe(7, 3));
        assert_eq!(bus.snapshot(&[7]).iter().len(), 0);
    }

    #[test]
    fn concurrent_multi_method_registration_is_atomic_for_posts() {
        let bus = EventBus::default();
        let start = Barrier::new(5);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    start.wait();
                    for _ in 0..1000 {
                        let snapshot = bus.snapshot(&[1, 2]);
                        let ids = snapshot.iter();
                        assert!(ids.len() == 0 || ids.eq([9, 7]));
                    }
                });
            }
            start.wait();
            for _ in 0..1000 {
                assert_eq!(
                    bus.subscribe_all(&[sub(1, 7, Priority::Normal), sub(2, 9, Priority::Early)]),
                    2
                );
                assert_eq!(bus.unsubscribe_all(&[(2, 9), (1, 7)]), 2);
            }
        });
        assert_eq!(bus.snapshot(&[1, 2]).iter().len(), 0);
    }
}
