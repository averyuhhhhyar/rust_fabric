// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! A public EditSession can contain arbitrary user-defined Change objects.
//! Keep the original on the JVM. The actor's single cursor holds only the
//! identity of the owner session and an occurrence slot in that session.
mod entities;
use super::{ChangeSet, History, identify, unavailable};
use crate::{Error, Result, extent::transfer, local_session};
use fabric::{
    java::{JByteArray, JObject, Java},
    server::commands::{Context, with_java_player},
};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub(super) struct Ticket {
    identity: Arc<str>,
    owner: i64,
    slot: i32,
    entity_key: i64,
    // Do not extend the native retention budget just because ownership moved.
    pub(super) charge: usize,
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.LiveEdits",
    descriptor = "(Lnet/minecraft/commands/CommandSourceStack;Ljava/lang/String;JIZLjava/lang/String;)Z"
)]
fn command(
    java: &mut Java,
    source: &JObject<'_>,
    identity: &str,
    owner: i64,
    slot: i32,
    redo: bool,
    cached: &str,
) -> fabric::Result<bool> {
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.LiveEdits",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;J[B)V"
)]
fn retain(
    java: &mut Java,
    level: &JObject<'_>,
    identity: &str,
    owner: i64,
    mask: &JObject<'_>,
) -> fabric::Result<()> {
}

#[fabric::java_method(class = "dev.rustfabric.worldedit.LiveEdits")]
fn invoke(
    java: &mut Java,
    operation: &JObject<'_>,
    slot: i32,
    instance: i64,
) -> fabric::Result<bool> {
}

#[allow(clippy::too_many_arguments)]
#[fabric::java_method(
    class = "dev.rustfabric.worldedit.LiveEdits",
    name = "materializePages",
    descriptor = "(Ljava/lang/Object;Ljava/lang/String;JI[IIII[B[BLjava/lang/String;J)Z"
)]
fn materialize(
    java: &mut Java,
    request: &JObject<'_>,
    dimension: &str,
    instance: i64,
    slot: i32,
    rows: &JObject<'_>,
    blocks: i32,
    offset: i32,
    total: i32,
    before: &JObject<'_>,
    after: &JObject<'_>,
    palette: &str,
    entity_key: i64,
) -> fabric::Result<bool> {
}

// Cap the whole transfer, including repeated writes. Prepare all rows before
// opening an archived EditSession. A partial transfer never claims a slot.
const MAX_ROWS: usize = 16 * super::BATCH;

// Each page is one JNI call. A row carries XYZ, both state or palette
// indices, the last write at this position, and one entry of a sorted
// position index. A complemented last-write index marks non-first writes.
// This also lets a plugin append to the public history without building
// another per-position map for all of the archived blocks.
const STRIDE: usize = 7;
type Row = [i32; STRIDE];

fn index_blocks(rows: &mut [Row]) -> Option<()> {
    let mut ordered = Vec::new();
    ordered.try_reserve_exact(rows.len()).ok()?;
    ordered.extend(0..rows.len() as i32);
    let position = |i: i32| {
        let [x, y, z, ..] = rows[i as usize];
        (y, z, x)
    };
    // Ordinary cuboid writes are already ordered Y/Z/X. The row number
    // breaks ties for repeated writes, even when they cross a page.
    ordered.sort_unstable_by_key(|&i| (position(i), i));
    for (row, &index) in rows.iter_mut().zip(&ordered) {
        row[6] = index;
    }
    let mut rest = ordered.as_slice();
    while let Some((&first, tail)) = rest.split_first() {
        let key = rows[first as usize];
        let count = tail
            .iter()
            .take_while(|&&i| rows[i as usize][..3] == key[..3])
            .count();
        let last = rest[count];
        rows[first as usize][5] = last;
        for &i in &tail[..count] {
            rows[i as usize][5] = !last;
        }
        rest = &tail[count..];
    }
    Some(())
}

struct Page {
    rows: Vec<Row>,
    before: Vec<u8>,
    after: Vec<u8>,
    palette: String,
}

impl Page {
    // A single palette and a single pair of tag streams cover all windows.
    // Both the tag keys and the block-to-biome boundary are global row indices.
    fn send(&self, mut receive: impl FnMut(i32, &[i32]) -> Result<bool>) -> Result<()> {
        if self.rows.is_empty() && !receive(0, &[])? {
            return Err(unavailable());
        }
        for (index, rows) in self.rows.chunks(super::BATCH).enumerate() {
            let offset = (index * super::BATCH) as i32;
            if !receive(offset, rows.as_flattened())? {
                return Err(unavailable());
            }
        }
        Ok(())
    }
}

fn page(change: &ChangeSet) -> Option<Page> {
    let count = change.blocks.len();
    let n = change
        .biomes
        .iter()
        .try_fold(count, |n, b| n.checked_add(b.len()))?;
    if n > MAX_ROWS || (n == 0 && change.occupants.is_empty()) {
        return None;
    }
    let mut out = Page {
        rows: Vec::new(),
        before: transfer::encode(&change.before, count).ok()?,
        after: transfer::encode(&change.after, count).ok()?,
        palette: String::new(),
    };
    out.rows.try_reserve_exact(n).ok()?;
    out.rows.extend(change.blocks.iter().map(|row| {
        [
            row.at.x,
            row.at.y,
            row.at.z,
            row.before.raw(),
            row.after.raw(),
            0,
            0,
        ]
    }));
    index_blocks(&mut out.rows)?;
    let mut keys = std::collections::HashMap::new();
    for batch in &change.biomes {
        for (at, old, new) in batch.rows() {
            let previous = palette_slot(&mut keys, &mut out.palette, old?.key())?;
            let current = palette_slot(&mut keys, &mut out.palette, new.key())?;
            out.rows.push([at.x, at.y, at.z, previous, current, 0, 0]);
        }
    }
    (out.rows.len() == n).then_some(out)
}

fn palette_slot<'a>(
    slots: &mut std::collections::HashMap<&'a str, i32>,
    keys: &mut String,
    key: &'a str,
) -> Option<i32> {
    if let Some(&slot) = slots.get(key) {
        return Some(slot);
    }
    if !keys.is_empty() {
        keys.push('\n')
    }
    if keys.len().checked_add(key.len())? > 1 << 20 {
        return None;
    }
    let slot = slots.len() as i32;
    slots.insert(key, slot);
    keys.push_str(key);
    Some(slot)
}

fn tag_array<'a>(java: &mut Java<'_, 'a>, data: &[u8]) -> fabric::Result<JObject<'a>> {
    if data.is_empty() {
        Ok(JObject::null())
    } else {
        Ok(java.env.byte_array_from_slice(data)?.into())
    }
}

impl Ticket {
    pub(super) fn replay(
        &self,
        source: &mut Context,
        redo: bool,
        cached: &str,
        instance: i64,
        rows: &mut Vec<crate::extent::entities::Changes>,
    ) -> Result<()> {
        entities::scoped(rows, self.entity_key, instance, redo, || {
            if !source.with_source_java(|java, raw| {
                command(
                    java,
                    raw,
                    &self.identity,
                    self.owner,
                    self.slot,
                    redo,
                    cached,
                )
            })? {
                return Err(unavailable());
            }
            Ok(())
        })
    }
}

impl History {
    fn tickets(&self) -> impl Iterator<Item = &Ticket> {
        self.past
            .iter()
            .chain(&self.future)
            .filter_map(|change| change.live.as_ref())
    }

    // A player may request much more history than the default fifteen.
    // Keep one bit per allocated JVM occurrence, not per configured entry.
    fn mask(&self) -> Vec<i8> {
        let mut bytes = Vec::new();
        for ticket in self.tickets() {
            let slot = ticket.slot as usize;
            let index = slot / 8;
            if index >= bytes.len() {
                bytes.resize(index + 1, 0);
            }
            bytes[index] |= 1 << (slot % 8);
        }
        bytes
    }

    fn free(mask: &[i8]) -> i32 {
        for (i, byte) in mask.iter().enumerate() {
            if *byte != -1 {
                return (i * 8) as i32 + byte.trailing_ones() as i32;
            }
        }
        (mask.len() * 8) as i32
    }

    /// Release unreachable JVM entries on a native branch, budget eviction
    /// or explicit clear. No JNI call when a command retains the same slots.
    fn update(&mut self, source: &mut Context, change: impl FnOnce(&mut Self)) -> Result<()> {
        let Some(ticket) = self.tickets().next().cloned() else {
            change(self);
            return Ok(());
        };
        let prior = self.tickets().count();
        change(self);
        // Native record and clear can only remove tickets.
        if self.tickets().count() != prior {
            let mask = self.mask();
            source.with_level_java(|java, level| {
                let bits = java.env.new_byte_array(mask.len())?;
                if !mask.is_empty() {
                    bits.set_region(java.env, 0, &mask)?;
                }
                retain(java, level, &ticket.identity, ticket.owner, &bits)
            })?;
        }
        Ok(())
    }

    pub(crate) fn record(&mut self, source: &mut Context, edit: ChangeSet) -> Result<()> {
        self.update(source, |history| history.remember(edit))
    }

    pub(crate) fn clear(&mut self, source: &mut Context) -> Result<()> {
        self.update(source, |history| *history = Self::default())
    }

    pub(crate) fn remove_owner(&mut self, owner: i64) {
        let keep = |row: &ChangeSet| row.live.as_ref().is_none_or(|ticket| ticket.owner != owner);
        self.past.retain(keep);
        self.future.retain(keep);
    }

    fn publish(
        &mut self,
        edit: ChangeSet,
        identity: Arc<str>,
        owner: i64,
        limit: usize,
    ) -> (i32, Vec<i8>) {
        let stale = self.tickets().find(|t| t.owner != owner).map(|t| t.owner);
        if let Some(stale) = stale {
            self.remove_owner(stale);
        }
        self.remember_with_budget(edit, Self::RETAINED_BYTES, limit);
        // Prune an abandoned redo branch before allocating the new occurrence.
        let kept = self.mask();
        let slot = Self::free(&kept);
        let Some(change) = self.past.back_mut() else {
            return (-1, kept);
        };
        change.live = Some(Ticket {
            identity,
            owner,
            slot,
            charge: 0,
            entity_key: 0,
        });
        (slot, kept)
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.HistoryBindings")]
fn remember<'a>(
    java: &mut Java<'_, 'a>,
    player: JObject<'a>,
    owner: i64,
    dimension: String,
    instance: i64,
    limit: i32,
    retained: JObject<'a>,
) -> fabric::Result<i32> {
    if owner <= 0 || instance <= 0 || limit <= 0 {
        return Ok(-1);
    }
    let output = java.env.cast_local::<JByteArray>(retained)?;
    let capacity = output.len(java.env)?;
    let mut kept = Vec::new();
    let slot = with_java_player(java, &player, |source| {
        let Some(identity) = source.player_id()? else {
            return Ok(-1);
        };
        if source.with_level(&dimension, |world| world.with_level_java(identify))? != Some(instance)
        {
            return Ok(-1);
        }
        let actor = local_session::for_actor(identity.clone());
        let Ok(mut current) = actor.try_borrow_mut() else {
            return Ok(-1);
        };
        if current.current_mut().is_none() {
            current.in_world(source.dimension()?);
        }
        let Some(state) = current.current_mut() else {
            return Ok(-1);
        };
        let edit = ChangeSet {
            dimension: dimension.into(),
            instance,
            affected: 1,
            ..ChangeSet::default()
        };
        // Check the scratch array before publishing. The new slot itself
        // can be one past the Java array and grows that array on return.
        if state
            .history
            .tickets()
            .any(|t| t.owner == owner && t.slot as usize / 8 >= capacity)
        {
            return Ok(-1);
        }
        let (slot, bits) = state
            .history
            .publish(edit, identity.into(), owner, limit as usize);
        kept = bits;
        Ok(slot)
    })?;
    if !kept.is_empty() {
        output.set_region(java.env, 0, &kept)?;
    }
    Ok(slot.unwrap_or(-1))
}

/// Direct API replay keeps the caller's Actor, BlockBag and original edit
/// in Java. The exclusive actor borrow rejects recursive cursor movement.
#[fabric::java_export(class = "dev.rustfabric.worldedit.HistoryBindings")]
fn step<'a>(
    java: &mut Java<'_, 'a>,
    request: JObject<'a>,
    identity: String,
    owner: i64,
    redo: bool,
) -> fabric::Result<i32> {
    let Some(actor) = local_session::existing(&identity) else {
        return Ok(0);
    };
    let Ok(mut current) = actor.try_borrow_mut() else {
        return Ok(-1);
    };
    let Some(state) = current.current_mut() else {
        return Ok(0);
    };
    let mut failure = -1;
    let free = History::free(&state.history.mask());
    match state.history.step_with(redo, |change| {
        if change.live.is_none() {
            let Some(data) = page(change) else {
                failure = -2;
                return Err(unavailable());
            };
            let entity_key = entities::occurrence(&change.occupants)?;
            let before = tag_array(java, &data.before)?;
            let after = tag_array(java, &data.after)?;
            let empty = JObject::null();
            data.send(|offset, cells| {
                let work = java.env.new_int_array(cells.len())?;
                work.set_region(java.env, 0, cells)?;
                let (old, new, names) = if offset == 0 {
                    (&before, &after, data.palette.as_str())
                } else {
                    (&empty, &empty, "")
                };
                Ok(materialize(
                    java,
                    &request,
                    &change.dimension,
                    change.instance,
                    free,
                    &work,
                    change.blocks.len() as i32,
                    offset,
                    data.rows.len() as i32,
                    old,
                    new,
                    names,
                    entity_key,
                )?)
            })?;
            // The mutable public edit now owns this occurrence. Subsequent
            // command/API calls must replay that exact object, even after
            // observers change its ChangeSet or recording policy.
            change.live = Some(Ticket {
                identity: identity.into(),
                owner,
                slot: free,
                charge: change.bytes(),
                entity_key,
            });
            change.blocks = Vec::new();
            change.biomes = Vec::new();
            change.before.clear();
            change.after.clear();
            change.tag_bytes = 0;
        }
        let ticket = change.live.as_ref().ok_or_else(unavailable)?;
        entities::scoped(
            &mut change.occupants,
            ticket.entity_key,
            change.instance,
            redo,
            || {
                if ticket.owner != owner || !invoke(java, &request, ticket.slot, change.instance)? {
                    return Err(unavailable());
                }
                Ok(())
            },
        )
    }) {
        Ok(changed) => Ok(i32::from(changed)),
        Err(Error::Game(error)) => Err(error),
        Err(_) => Ok(failure),
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.HistoryBindings")]
fn clear(identity: String, owner: i64, retire: bool) -> bool {
    let Some(actor) = local_session::existing(&identity) else {
        return true;
    };
    let Ok(mut current) = actor.try_borrow_mut() else {
        if retire {
            // JVM clear(true) has released the objects even though the
            // cursor is in use. Never queue an ordinary recursive clear.
            local_session::defer_history_removal(&identity, owner);
        }
        return retire;
    };
    if let Some(state) = current.current_mut() {
        if retire {
            state.history.remove_owner(owner);
        } else {
            state.history = History::default();
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_block_links_use_global_row_numbers_on_both_sides_of_a_page() {
        let edge = super::super::BATCH;
        let mut rows = vec![[0; STRIDE]; edge + 4];
        for (i, row) in rows.iter_mut().enumerate() {
            row[0] = -(i as i32);
        }
        rows[edge + 1][0] = 0;
        rows[edge + 2][0] = -1;
        rows[edge + 3][0] = 0;
        index_blocks(&mut rows).unwrap();
        assert_eq!(rows[0][5], (edge + 3) as i32);
        assert_eq!(rows[edge + 1][5], !((edge + 3) as i32));
        assert_eq!(rows[edge + 3][5], !((edge + 3) as i32));
        assert_eq!(rows[1][5], (edge + 2) as i32);
        assert_eq!(rows[edge + 2][5], !((edge + 2) as i32));
        let index: Vec<_> = rows.iter().map(|r| r[6] as usize).collect();
        assert_eq!(&index[edge - 1..], &[1, edge + 2, 0, edge + 1, edge + 3]);
        assert!(
            index
                .windows(2)
                .all(|pair| rows[pair[0]][0] <= rows[pair[1]][0])
        );
    }

    #[test]
    fn complete_pages_capture_both_tag_sets_and_reject_unsupported_actions() {
        use fabric::server::blocks::{BlockPos, StateId};
        let mut change = ChangeSet::default();
        assert!(page(&change).is_none());
        let at = BlockPos::new(-42, 96, 103);
        let air = StateId::from_raw(0).unwrap();
        let stone = StateId::from_raw(1).unwrap();
        change.record(at, air, stone, None, None);
        change.record(at, stone, air, None, None);
        assert!(page(&change).is_some());
        assert_eq!(
            page(&change).unwrap().rows,
            [[-42, 96, 103, 0, 1, 1, 0], [-42, 96, 103, 1, 0, !1, 1]]
        );
        let payload: Arc<[u8]> = Arc::from([10, 0, 0, 0]);
        change.before.insert(0, payload.clone());
        change.after.insert(1, payload.clone());
        let packed = page(&change).unwrap();
        assert_eq!(transfer::tags(&packed.before, 2).unwrap(), change.before);
        assert_eq!(transfer::tags(&packed.after, 2).unwrap(), change.after);
        change.after.insert(2, payload);
        assert!(page(&change).is_none());
        change.before.clear();
        change.after.clear();
        change
            .occupants
            .push(crate::extent::entities::Changes::interrupted_redo());
        assert_eq!(page(&change).unwrap().rows.len(), 2);
        change.blocks.clear();
        let empty = page(&change).unwrap();
        let mut sent = 0;
        empty
            .send(|offset, rows| {
                assert_eq!(offset, 0);
                assert!(rows.is_empty());
                sent += 1;
                Ok(true)
            })
            .unwrap();
        assert_eq!(sent, 1);
        change.occupants.clear();
        assert!(page(&change).is_none());
    }

    fn repeated(count: usize) -> ChangeSet {
        use fabric::server::blocks::{BlockPos, StateId};
        let mut change = ChangeSet::default();
        let air = StateId::from_raw(0).unwrap();
        let stone = StateId::from_raw(1).unwrap();
        for x in 0..count {
            change.record(BlockPos::new(x as i32, 0, 0), air, stone, None, None);
        }
        change
    }

    #[test]
    fn page_edges_keep_global_positions_and_tag_indices() {
        let edge = super::super::BATCH;
        for n in [
            edge - 1,
            edge,
            edge + 1,
            4 * edge - 1,
            4 * edge,
            4 * edge + 1,
            MAX_ROWS,
        ] {
            let mut change = repeated(n);
            let nbt: Arc<[u8]> = Arc::from([10, 0, 0, 0]);
            change.after.insert(n - 1, nbt.clone());
            change.before.insert(edge - 2, nbt);
            let payload = page(&change).unwrap();
            let mut seen = 0;
            payload
                .send(|offset, cells| {
                    assert_eq!(offset as usize, seen);
                    assert!(cells.len() <= edge * STRIDE);
                    let (rows, remainder) = cells.as_chunks::<STRIDE>();
                    assert!(remainder.is_empty());
                    for row in rows {
                        assert_eq!(*row, [seen as i32, 0, 0, 0, 1, seen as i32, seen as i32]);
                        seen += 1;
                    }
                    Ok(true)
                })
                .unwrap();
            assert_eq!(seen, n);
            assert_eq!(transfer::tags(&payload.after, n).unwrap(), change.after);
            assert_eq!(transfer::tags(&payload.before, n).unwrap(), change.before);
        }
        assert!(page(&repeated(MAX_ROWS + 1)).is_none());
    }

    #[test]
    fn partial_transfer_failure_and_cancellation_preserve_native_replay() {
        let mut history = History::default();
        let n = super::super::BATCH * 2 + 1;
        history.remember(repeated(n));
        let original = history.past.back().unwrap().bytes();
        for stopped in [false, true] {
            let mut calls = 0;
            let result = history.step_with(false, |edit| {
                page(edit).unwrap().send(|offset, _| {
                    calls += 1;
                    if offset == 0 {
                        return Ok(true);
                    }
                    if stopped {
                        Err(unavailable())
                    } else {
                        Ok(false)
                    }
                })
            });
            assert!(result.is_err());
            assert_eq!(calls, 2);
            let pending = history.past.back().unwrap();
            assert!(pending.live.is_none() && history.future.is_empty());
            assert_eq!(pending.blocks.len(), n);
            assert_eq!(pending.bytes(), original);
        }
        history
            .step_with(false, |edit| {
                page(edit).unwrap().send(|_, _| Ok(true))?;
                edit.live = Some(Ticket {
                    identity: "fixture".into(),
                    owner: 9,
                    slot: 0,
                    charge: edit.bytes(),
                    entity_key: 0,
                });
                edit.blocks = Vec::new();
                Ok(())
            })
            .unwrap();
        assert!(history.past.is_empty());
        assert_eq!(history.future[0].bytes(), original);
        history.step_with(true, |_| Ok(())).unwrap();
        history.remember_with_budget(repeated(1), original, 15);
        assert_eq!(history.past.len(), 1);
        assert_eq!(history.tickets().count(), 0);
    }

    #[test]
    fn biome_keys_in_distinct_batches_share_one_bounded_palette() {
        let mut keys = std::collections::HashMap::new();
        let mut text = String::new();
        let mut translate = |key| palette_slot(&mut keys, &mut text, key);
        assert_eq!(translate("minecraft:plains"), Some(0));
        assert_eq!(translate("pack:forest"), Some(1));
        assert_eq!(translate("minecraft:plains"), Some(0));
        assert_eq!(translate("test:third"), Some(2));
        assert_eq!(text, "minecraft:plains\npack:forest\ntest:third");
        let large = "x".repeat(1 << 20);
        assert!(palette_slot(&mut keys, &mut text, &large).is_none());
    }

    fn edit() -> ChangeSet {
        ChangeSet {
            affected: 1,
            ..ChangeSet::default()
        }
    }

    #[test]
    fn nested_detaches_prune_both_sides_without_discarding_native_edits() {
        local_session::clear();
        let owner = local_session::for_actor("a".into());
        {
            let mut actor = owner.borrow_mut();
            let history = &mut actor.in_world("home".into()).0.history;
            history.remember(edit());
            assert_eq!(history.publish(edit(), "a".into(), 10, 15), (0, vec![]));
            history.remember(edit());
            history.publish(edit(), "a".into(), 10, 15);
            history
                .step_with(false, |_| {
                    assert!(!clear("a".into(), 10, false));
                    for id in [9, 10, 10, 11] {
                        assert!(clear("a".into(), id, true));
                        assert!(
                            local_session::existing("a")
                                .unwrap()
                                .try_borrow_mut()
                                .is_err()
                        );
                    }
                    Ok(())
                })
                .unwrap();
            history.step_with(false, |_| Ok(())).unwrap();
            assert_eq!(history.mask(), vec![3]);
        }
        let other = local_session::for_actor("b".into());
        let mut other = other.borrow_mut();
        let unaffected = &mut other.in_world("home".into()).0.history;
        unaffected.publish(edit(), "b".into(), 10, 15);
        let again = local_session::existing("a").unwrap();
        assert!(std::rc::Rc::ptr_eq(&owner, &again));
        {
            let mut actor = again.borrow_mut();
            let history = &mut actor.in_world("away".into()).0.history;
            assert!(history.mask().is_empty());
            assert_eq!((history.past.len(), history.future.len()), (1, 1));
            assert_eq!(history.publish(edit(), "a".into(), 12, 15), (0, vec![]));
            assert!(clear("a".into(), 10, true));
        }
        let fresh = local_session::existing("a").unwrap();
        assert_eq!(
            fresh.borrow_mut().current_mut().unwrap().history.mask(),
            vec![1]
        );
        assert_eq!(unaffected.mask(), vec![1]);
        local_session::clear();
    }

    #[test]
    fn mixed_cursor_branches_without_reusing_a_retained_occurrence() {
        let mut history = History::default();
        let publish = |h: &mut History| h.publish(edit(), "actor".into(), 10, 15);
        assert_eq!(publish(&mut history), (0, vec![]));
        history.remember(edit());
        assert_eq!(publish(&mut history), (1, vec![1]));
        assert_eq!(history.mask(), vec![3]);
        assert!(
            history
                .step_with(false, |row| {
                    assert_eq!(row.live.as_ref().unwrap().slot, 1);
                    Ok(())
                })
                .unwrap()
        );
        assert!(
            history
                .step_with(false, |row| {
                    assert!(row.live.is_none());
                    Ok(())
                })
                .unwrap()
        );
        assert_eq!(history.mask(), vec![3]);
        assert_eq!(publish(&mut history), (1, vec![1]));
        assert!(history.future.is_empty());
        assert_eq!(history.past.len(), 2);
        history.step_with(false, |_| Ok(())).unwrap();
        history.remember(edit());
        assert_eq!(history.mask(), vec![1]);
        history.remove_owner(10);
        assert_eq!(history.past.len(), 1);
        assert!(history.past[0].live.is_none());
    }

    #[test]
    fn retirement_and_jvm_capacity_do_not_leak_across_owners() {
        let mut history = History::default();
        for i in 0..48 {
            let (next, bits) = history.publish(edit(), "actor".into(), 10, 15);
            assert_eq!(i % 15, next);
            assert_eq!(
                bits.get(next as usize / 8).copied().unwrap_or(0) & (1 << (next % 8)),
                0
            );
            assert_eq!(
                history.mask().iter().map(|b| b.count_ones()).sum::<u32>(),
                (i as u32 + 1).min(15)
            );
        }
        history.step_with(false, |_| Ok(())).unwrap();
        assert_eq!(history.publish(edit(), "actor".into(), 11, 15), (0, vec![]));
        history.remove_owner(10);
        assert_eq!(history.past.len(), 1);
        history.step_with(false, |_| Ok(())).unwrap();
        history.remove_owner(11);
        assert!(history.past.is_empty() && history.future.is_empty());
        for _ in 0..10 {
            history.publish(edit(), "actor".into(), 12, 2);
        }
        assert_eq!(history.mask(), vec![3]);
    }

    #[test]
    fn live_occurrences_cross_byte_and_word_boundaries_and_shrink_after_reload() {
        let mut history = History::default();
        for i in 0..140 {
            let (slot, mask) = history.publish(edit(), "a".into(), 4, 65);
            assert_eq!(slot, i % 65);
            assert_eq!(History::free(&mask), slot);
            assert_eq!(history.tickets().count(), ((i + 1) as usize).min(65));
        }
        for _ in 0..6 {
            history.step_with(false, |_| Ok(())).unwrap();
        }
        let (slot, mask) = history.publish(edit(), "a".into(), 4, 15);
        assert!(history.future.is_empty());
        assert_eq!(history.past.len(), 15);
        assert_eq!(slot, History::free(&mask));
        assert_eq!(mask.len(), 9);
        assert_eq!(History::free(&[-1, -1, -1, -1, -1, -1, -1, -1]), 64);
        assert_eq!(history.publish(edit(), "b".into(), 5, 15), (0, vec![]));
        assert_eq!(history.mask(), vec![1]);
    }
}
