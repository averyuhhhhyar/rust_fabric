// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! One global mask per actor. The filter itself travels with the actor's
//! current dimension so stateful masks do not get copied or restarted.

use super::{SESSIONS, write};
use crate::{Error, Result, command::spatial::Filter, function::Mask};
use std::{
    cell::Cell,
    sync::atomic::{AtomicI64, Ordering},
};

#[derive(Default)]
pub(super) struct Scope {
    // 0 is cleared, -1 is JVM-owned, positive values name command masks.
    version: Cell<i64>,
    pending: Cell<Option<Install>>,
}

enum Install {
    Clear,
    Constant(bool),
    Plugin(i64),
}

impl Scope {
    pub(super) fn retire(&self) {
        self.version.set(0);
        self.pending.set(Some(Install::Clear));
    }

    pub(super) fn sync(&self, current: &mut Option<Mask>) {
        if let Some(update) = self.pending.take() {
            *current = match update {
                Install::Clear => None,
                Install::Plugin(binding) => Some(Mask::positioned(Filter::Plugin(binding))),
                Install::Constant(value) => Some(Mask::positioned(Filter::Constant(value))),
            };
        }
    }
}

fn scope<T>(key: &str, f: impl FnOnce(&Scope) -> T) -> Option<T> {
    SESSIONS.with_borrow(|all| all.get(key).map(|entry| f(&entry.policy.mask)))
}

// The owning command has already validated the complete input.
pub(crate) fn replace(key: &str, target: &mut Option<Mask>, mask: Option<Mask>) -> Result<()> {
    // A surviving old view cannot acquire a new mask, even if the same
    // account is removed and re-created on the same server thread.
    static NEXT: AtomicI64 = AtomicI64::new(1);
    let generation = if mask.is_some() {
        NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| Error::message("Mask generation exhausted."))?
    } else {
        0
    };
    scope(key, |binding| {
        binding.pending.set(None);
        binding.version.set(generation);
    })
    .ok_or_else(|| Error::message("The edit session has closed."))?;
    *target = mask;
    Ok(())
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionMasks", abi = "panama")]
fn version(identity: &[u8]) -> i64 {
    let Ok(key) = str::from_utf8(identity) else {
        return 0;
    };
    if key.is_empty() {
        return 0;
    }
    scope(key, |binding| binding.version.get()).unwrap_or_default()
}

// Clear, always true, and always false. Only exact JVM singleton identity
// permits folding a mask without observing user-defined test() calls.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionMasks", abi = "panama")]
fn install(identity: &[u8], action: i32) -> bool {
    let Ok(key) = str::from_utf8(identity) else {
        return false;
    };
    if key.is_empty() || !(0..=2).contains(&action) {
        return false;
    }
    write(key, 0, |policy| {
        if action == 0 {
            policy.mask.retire();
        } else {
            policy.mask.version.set(-1);
            policy
                .mask
                .pending
                .set(Some(Install::Constant(action == 1)));
        }
    }) == 0
}

pub(crate) fn matches(key: &str, generation: i64) -> bool {
    generation > 0 && scope(key, |mask| mask.version.get()) == Some(generation)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionMasks", abi = "panama")]
fn plugin(identity: &[u8], binding: i64) -> bool {
    let Ok(key) = str::from_utf8(identity) else {
        return false;
    };
    !key.is_empty()
        && binding > 0
        && write(key, 0, |policy| {
            policy.mask.version.set(-1);
            policy.mask.pending.set(Some(Install::Plugin(binding)));
        }) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_session::{clear, disconnect, existing, for_actor};

    fn answer(mask: &Option<Mask>) -> Option<bool> {
        match mask.as_ref()?.filter.as_deref()? {
            Filter::Constant(value) => Some(*value),
            _ => panic!("expected a constant"),
        }
    }

    #[test]
    fn owner_guard_rejects_nested_edits_and_releases_after_unwind() {
        clear();
        assert!(!plugin(b"a", 0));
        assert!(plugin(b"a", 42));
        let owner = for_actor("a".into());
        let blocked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut actor = owner.borrow_mut();
            let (state, _) = actor.in_world("home".into());
            assert!(matches!(
                state.mask.as_ref().unwrap().filter.as_deref(),
                Some(Filter::Plugin(42))
            ));
            assert!(!plugin(b"a", 99));
            panic!("unwind active owner");
        }));
        assert_eq!(
            blocked.unwrap_err().downcast_ref::<&str>(),
            Some(&"unwind active owner")
        );
        assert!(install(b"a", 0));
        assert!(owner.borrow_mut().current_mut().unwrap().mask.is_none());
        assert!(plugin(b"a", 43));
        let mut actor = owner.borrow_mut();
        actor.current_mut().unwrap();
        super::super::reorder(b"a", -1);
        drop(actor);
        assert!(owner.borrow_mut().current_mut().unwrap().mask.is_none());
        clear();
    }

    #[test]
    fn installation_and_retirement_follow_the_actor() {
        clear();
        assert!(!install(b"", 1));
        assert!(!install(&[0xff], 2));
        assert!(!install(b"a", 3));
        assert_eq!(version(b"a"), 0);
        assert!(existing("a").is_none());
        assert!(install(b"a", 2));
        let owner = for_actor("a".into());
        let mut actor = owner.borrow_mut();
        let (home, _) = actor.in_world("home".into());
        assert_eq!(answer(&home.mask), Some(false));
        assert!(!install(b"a", 1));
        assert_eq!(version(b"a"), -1);
        assert_eq!(version(b"b"), 0);
        replace(
            "a",
            &mut home.mask,
            Some(Mask::positioned(Filter::Constant(true))),
        )
        .unwrap();
        let first = version(b"a");
        assert!(matches("a", first));
        assert!(!matches("b", first));
        let (away, _) = actor.in_world("away".into());
        assert_eq!(answer(&away.mask), Some(true));
        replace("a", &mut away.mask, None).unwrap();
        assert_eq!(version(b"a"), 0);
        assert!(actor.in_world("home".into()).0.mask.is_none());
        drop(actor);
        assert!(install(b"a", 1));
        disconnect("a");
        assert_eq!(
            answer(&owner.borrow_mut().current_mut().unwrap().mask),
            Some(true)
        );
        super::super::reorder(b"a", -1);
        assert!(owner.borrow_mut().current_mut().unwrap().mask.is_none());
        assert_eq!(version(b"a"), 0);
        clear();
        let fresh = for_actor("a".into());
        let mut fresh = fresh.borrow_mut();
        replace(
            "a",
            &mut fresh.in_world("home".into()).0.mask,
            Some(Mask::positioned(Filter::Constant(false))),
        )
        .unwrap();
        assert!(version(b"a") > first);
        assert!(!matches("a", first));
        clear();
    }
}
