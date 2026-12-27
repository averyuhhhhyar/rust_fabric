// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A Java change is an occurrence marker. Only the owning history step
//! lends it detached entity records, synchronously on the current thread.
use super::{identify, unavailable};
use crate::{Result, extent::entities::Changes};
use fabric::java::{JObject, Java};
use std::{
    cell::RefCell,
    sync::atomic::{AtomicI64, Ordering},
};

pub(super) fn occurrence(entities: &[Changes]) -> Result<i64> {
    if entities.is_empty() {
        return Ok(0);
    }
    static NEXT: AtomicI64 = AtomicI64::new(1);
    NEXT.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .map_err(|_| unavailable())
}

struct Replay {
    key: i64,
    instance: i64,
    redo: bool,
    started: bool,
    completed: bool,
    rows: Vec<Changes>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Replay>> = const { RefCell::new(None) };
}

struct Restore<'a>(&'a mut Vec<Changes>);

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        *self.0 = ACTIVE.take().expect("owned synchronous replay").rows;
    }
}

pub(super) fn scoped(
    rows: &mut Vec<Changes>,
    key: i64,
    instance: i64,
    redo: bool,
    run: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if key == 0 && rows.is_empty() {
        return run();
    }
    if key <= 0 || instance <= 0 || rows.is_empty() {
        return Err(unavailable());
    }
    ACTIVE.with(|slot| {
        let mut active = slot.try_borrow_mut().map_err(|_| unavailable())?;
        if active.is_some() {
            return Err(unavailable());
        }
        *active = Some(Replay {
            key,
            instance,
            redo,
            started: false,
            completed: false,
            rows: std::mem::take(rows),
        });
        Ok(())
    })?;
    let _restore = Restore(rows);
    run()?;
    if ACTIVE.with_borrow(|slot| slot.as_ref().is_some_and(|state| state.completed)) {
        Ok(())
    } else {
        Err(unavailable())
    }
}

fn visit(
    key: i64,
    instance: i64,
    redo: bool,
    mut apply: impl FnMut(&mut Changes) -> Result<()>,
) -> Result<()> {
    ACTIVE.with(|slot| {
        let mut active = slot.try_borrow_mut().map_err(|_| unavailable())?;
        let state = active.as_mut().ok_or_else(unavailable)?;
        if state.started || state.key != key || state.instance != instance || state.redo != redo {
            return Err(unavailable());
        }
        state.started = true;
        if redo {
            for row in &mut state.rows {
                apply(row)?;
            }
        } else {
            for row in state.rows.iter_mut().rev() {
                apply(row)?;
            }
        }
        state.completed = true;
        Ok(())
    })
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.LiveEdits",
    name = "entityWorld",
    descriptor = "(Ljava/lang/Object;J)Lnet/minecraft/server/level/ServerLevel;"
)]
fn world<'a>(
    java: &mut Java<'_, 'a>,
    marker: &JObject<'a>,
    key: i64,
) -> fabric::Result<JObject<'a>> {
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.HistoryBindings")]
fn entities<'a>(
    java: &mut Java<'_, 'a>,
    marker: JObject<'a>,
    key: i64,
    redo: bool,
) -> fabric::Result<bool> {
    let level = world(java, &marker, key)?;
    if level.is_null() {
        return Ok(false);
    }
    let instance = identify(java, &level)?;
    match visit(key, instance, redo, |row| {
        row.replay_java(java, &level, redo)
    }) {
        Ok(()) => Ok(true),
        Err(crate::Error::Game(error)) => Err(error),
        Err(_) => Ok(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occurrence_rejects_reentry_reuse_wrong_level_and_stale_direction() {
        let mut rows = vec![Changes::interrupted_redo()];
        let id = occurrence(&rows).unwrap();
        let other = occurrence(&rows).unwrap();
        assert_ne!(id, other);
        let denied = |key, instance, redo| {
            assert!(visit(key, instance, redo, |_| panic!("invalid replay")).is_err())
        };
        denied(id, 18, true);
        scoped(&mut rows, id, 18, true, || {
            denied(other, 18, true);
            denied(id, 17, true);
            denied(id, 18, false);
            visit(id, 18, true, |_| {
                denied(id, 18, true);
                let mut nested = vec![Changes::interrupted_redo()];
                assert!(scoped(&mut nested, other, 18, true, || panic!("re-entered")).is_err());
                assert!(nested[0].is_recorded());
                Ok(())
            })?;
            denied(id, 18, true);
            Ok(())
        })
        .unwrap();
        denied(id, 18, true);
        assert!(rows[0].is_recorded());
    }

    #[test]
    fn panics_and_incomplete_callbacks_leave_confirmations_for_retry() {
        let mut rows = vec![Changes::interrupted_redo(), Changes::interrupted_redo()];
        let key = occurrence(&rows).unwrap();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            scoped(&mut rows, key, 4, false, || {
                visit(key, 4, false, |row| {
                    row.finish_undo();
                    panic!("interruption")
                })
            })
        }));
        assert!(result.is_err());
        assert_eq!(rows.len(), 2);
        assert!(rows[0].is_recorded());
        assert!(!rows[1].is_recorded());
        assert!(scoped(&mut rows, key, 4, true, || Ok(())).is_err());
        assert!(
            scoped(&mut rows, key, 4, true, || visit(key, 4, true, |_| Err(
                unavailable()
            )))
            .is_err()
        );
        scoped(&mut rows, key, 4, true, || visit(key, 4, true, |_| Ok(()))).unwrap();
        assert!(rows[0].is_recorded());
    }
    #[test]
    fn a_new_live_edit_after_partial_redo_must_retain_the_previous_occurrence() {
        use super::super::{ChangeSet, History, Ticket};
        let mut history = History::default();
        let mut edit = ChangeSet::default();
        edit.occupants.push(Changes::interrupted_redo());
        let key = occurrence(&edit.occupants).unwrap();
        let charge = edit.bytes();
        edit.live = Some(Ticket {
            identity: "fixture".into(),
            owner: 122,
            slot: 0,
            entity_key: key,
            charge,
        });
        history.future.push(edit);
        let next = ChangeSet {
            affected: 1,
            ..ChangeSet::default()
        };
        assert_eq!(
            history.publish(next, "fixture".into(), 122, 15),
            (1, vec![1])
        );
        assert!(history.future.is_empty());
        assert_eq!(history.mask(), vec![3]);
        assert!(history.step_with(false, |_| Ok(())).unwrap());
        assert!(
            history
                .step_with(false, |edit| {
                    assert_eq!(edit.bytes(), charge);
                    let id = edit.live.as_ref().unwrap().entity_key;
                    assert_eq!(id, key);
                    scoped(&mut edit.occupants, id, 2, false, || {
                        visit(key, 2, false, |row| {
                            assert!(row.is_recorded());
                            Ok(())
                        })
                    })
                })
                .unwrap()
        );
        assert_eq!(history.mask(), vec![3]);
        assert!(!history.has_partial_redo());
    }
}
