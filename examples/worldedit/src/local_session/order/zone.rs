// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Snapshot display follows the actor. Retain the JVM's ZoneId, not a fixed
//! UTC offset, so each query resolves daylight saving for its own date.

use super::{SESSIONS, write};

pub(crate) fn current(key: &str) -> String {
    SESSIONS.with_borrow(|all| {
        all.get(key)
            .map(|entry| entry.policy.zone.borrow().clone())
            .unwrap_or_default()
    })
}

// The command owns the actor and has already resolved this ID in the JVM.
pub(crate) fn publish(key: &str, name: &str) -> crate::Result<()> {
    SESSIONS.with_borrow(|all| {
        let entry = all
            .get(key)
            .ok_or_else(|| crate::Error::message("The edit session has closed."))?;
        name.clone_into(&mut entry.policy.zone.borrow_mut());
        Ok(())
    })
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionZone")]
fn read(identity: String) -> String {
    if identity.is_empty() {
        return String::new();
    }
    current(&identity)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionZone")]
fn store(identity: String, name: String) -> bool {
    !identity.is_empty()
        && !name.is_empty()
        && write(&identity, 0, |policy| *policy.zone.borrow_mut() = name) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_session::{clear, disconnect, existing, for_actor};

    #[test]
    fn time_zone_follows_actor_until_retirement() {
        clear();
        assert!(current("a").is_empty());
        assert!(publish("missing", "UTC").is_err());
        assert!(existing("a").is_none() && existing("missing").is_none());
        assert!(!store(String::new(), "UTC".into()));
        assert!(store("a".into(), "UTC".into()));
        let owner = for_actor("a".into());
        let mut actor = owner.borrow_mut();
        actor.in_world("home".into());
        assert_eq!(read("a".into()), "UTC");
        publish("a", "Asia/Kathmandu").unwrap();
        assert!(!store("a".into(), "UTC".into()));
        actor.in_world("elsewhere".into());
        assert_eq!(current("a"), "Asia/Kathmandu");
        assert!(current("b").is_empty());
        drop(actor);
        disconnect("a");
        assert_eq!(read("a".into()), "Asia/Kathmandu");
        assert_eq!(super::super::reorder(b"a", -1), 2);
        assert!(current("a").is_empty());
        clear();
    }
}
