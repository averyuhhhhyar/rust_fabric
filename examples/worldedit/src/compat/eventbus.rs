// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! WorldEdit's JVM event bus plans each concrete event once per registry snapshot.
//! Java owns classes, equality and handler lifetimes. Dense IDs live for this call only.

use crate::util::eventbus::{EventBus, Priority, Subscription};

fn priority(code: u8) -> Option<Priority> {
    Some(match code {
        0 => Priority::VeryEarly,
        1 => Priority::Early,
        2 => Priority::Normal,
        3 => Priority::Late,
        4 => Priority::VeryLate,
        _ => return None,
    })
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.EventDispatch", abi = "panama")]
fn order(groups: &[i32], priorities: &[u8], slots: &mut [i32]) -> bool {
    if slots.len() != priorities.len() || i32::try_from(slots.len()).is_err() {
        return false;
    }
    let mut subscriptions = Vec::with_capacity(slots.len());
    let mut types = Vec::with_capacity(groups.len());
    for &count in groups {
        let event_type = types.len() as i64 + 1;
        types.push(event_type);
        let Ok(count) = usize::try_from(count) else {
            return false;
        };
        if count == 0 || count > slots.len() - subscriptions.len() {
            return false;
        }
        let start = subscriptions.len();
        for &code in &priorities[start..start + count] {
            let Some(priority) = priority(code) else {
                return false;
            };
            subscriptions.push(Subscription {
                event_type,
                handler: subscriptions.len() as i64 + 1,
                priority,
            });
        }
    }
    if subscriptions.len() != slots.len() {
        return false;
    }
    let bus = EventBus::default();
    if bus.subscribe_all(&subscriptions) != subscriptions.len() {
        return false;
    }
    for (slot, handler) in slots.iter_mut().zip(bus.snapshot(&types).iter()) {
        *slot = (handler - 1) as i32;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::order;

    #[test]
    fn equal_priority_is_stable_even_across_event_types() {
        let mut result = [-1; 5];
        assert!(order(&[2, 3], &[2, 1, 1, 4, 0], &mut result));
        assert_eq!(result, [4, 1, 2, 0, 3]);
    }

    #[test]
    fn malformed_registry_leaves_caller_slots_untouched() {
        let mut result = [-1; 2];
        for bad in [&[1, 0][..], &[-1], &[1], &[3], &[i32::MAX]] {
            assert!(!order(bad, &[1, 2], &mut result));
        }
        assert!(!order(&[2], &[1, 5], &mut result));
        assert!(!order(&[2], &[1], &mut result));
        assert_eq!(result, [-1; 2]);
    }
}
