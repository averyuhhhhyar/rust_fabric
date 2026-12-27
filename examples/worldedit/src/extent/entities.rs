// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Detached snapshots. Never persist runtime handles. Reading a file
//! never activates an entity. Explicit paste uses the imports preflight.
pub(crate) mod imports;
pub(crate) mod session;

use crate::{
    Error, Result,
    math::{BlockVector3 as Point, transform::Transform},
    regions::Selection,
};
use fabric::{
    java::{JByteArray, JObject, Java},
    server::commands::Context,
};
use std::sync::Arc;

pub(super) const BUDGET: usize = 4 * 1024 * 1024;
pub(super) const MAX_COUNT: usize = 1024;

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ClipboardEntities",
    name = "capture",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;[I)[B"
)]
fn snapshot<'a>(
    java: &mut Java<'_, 'a>,
    level: &JObject<'a>,
    bounds: &JObject<'a>,
) -> fabric::Result<JObject<'a>> {
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ClipboardEntities",
    name = "change",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Z[B)[B"
)]
fn change<'a>(
    java: &mut Java<'_, 'a>,
    level: &JObject<'a>,
    create: bool,
    rows: &JObject<'a>,
) -> fabric::Result<JObject<'a>> {
}

fn malformed() -> Error {
    Error::message("Invalid clipboard entity data.")
}
fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N]> {
    let (value, rest) = bytes.split_first_chunk::<N>().ok_or_else(malformed)?;
    *bytes = rest;
    Ok(*value)
}

// Runtime id followed by the UUID. On undo both must match in this
// operation's level. Recreating a copy replaces this handle on each replay.
type Identity = [u8; 20];

#[derive(Clone)]
pub(crate) struct Snapshot {
    key: Option<Identity>,
    // A vehicle is one WorldEdit operation. These additional handles belong
    // only to a live paste, never to a detached clipboard or file.
    riders: Box<[Identity]>,
    rider_count: u16,
    incomplete: bool,
    position: [f64; 3],
    yaw: f32,
    pitch: f32,
    tag: Arc<[u8]>,
}

pub(crate) fn capture(
    source: &mut Context,
    selection: &Selection,
    destructive: bool,
) -> Result<Vec<Snapshot>> {
    let lo = selection.bounds.min();
    let hi = selection.bounds.max();
    let bytes = source
        .with_level_java(|java, level| {
            let bounds = java.env.new_int_array(6)?;
            bounds.set_region(java.env, 0, &[lo.x, lo.y, lo.z, hi.x, hi.y, hi.z])?;
            let result = snapshot(java, level, &bounds)?;
            if result.is_null() {
                return Ok(None);
            }
            let array = java.env.cast_local::<JByteArray>(result)?;
            java.env.convert_byte_array(&array).map(Some)
        })?
        .ok_or_else(|| Error::message("Clipboard entity limit exceeded."))?;
    let rows = decode(&bytes, selection)?;
    if destructive && rows.iter().any(|row| row.rider_count != 0) {
        return Err(Error::message(
            "Cannot cut or move a vehicle carrying passengers. Dismount passengers or omit -e.",
        ));
    }
    Ok(rows)
}

fn decode(mut bytes: &[u8], selection: &Selection) -> Result<Vec<Snapshot>> {
    if bytes.len() > BUDGET {
        return Err(malformed());
    }
    let mut result = Vec::new();
    let mut count = 0;
    while !bytes.is_empty() {
        count += 1;
        if count > MAX_COUNT {
            return Err(malformed());
        }
        let key = Some(take(&mut bytes)?);
        let position = [
            f64::from_be_bytes(take(&mut bytes)?),
            f64::from_be_bytes(take(&mut bytes)?),
            f64::from_be_bytes(take(&mut bytes)?),
        ];
        let yaw = f32::from_be_bytes(take(&mut bytes)?);
        let pitch = f32::from_be_bytes(take(&mut bytes)?);
        // -1 marks an unsupported group, -N a group of N members,
        // followed by a normal length. The common single keeps its encoding.
        let header = i32::from_be_bytes(take(&mut bytes)?);
        let (rider_count, size) = if header < -1 {
            let riders = header.unsigned_abs() as usize - 1;
            count += riders;
            if count > MAX_COUNT {
                return Err(malformed());
            }
            (
                riders as u16,
                u32::from_be_bytes(take(&mut bytes)?) as usize,
            )
        } else {
            (0, header as u32 as usize)
        };
        if size == 0
            || position.iter().any(|v| !v.is_finite())
            || !yaw.is_finite()
            || !pitch.is_finite()
        {
            return Err(malformed());
        }
        let [x, y, z] = position.map(|n| n.floor() as i32);
        let selected = selection.contains(Point::new(x, y, z));
        // The Java broad phase also visits positions outside a curved region.
        if header == -1 {
            if selected {
                return Err(Error::message(
                    "Cannot copy a player or unsupported passenger group. Dismount passengers or omit -e.",
                ));
            }
            continue;
        }
        let tag = bytes.split_off(..size).ok_or_else(malformed)?;
        if selected {
            result.push(Snapshot {
                key,
                rider_count,
                riders: Box::default(),
                incomplete: false,
                position,
                yaw,
                pitch,
                tag: tag.into(),
            });
        }
    }
    Ok(result)
}

/// ForwardExtentCopy copies into the clipboard around the selection
/// minimum. Even an identity transform normalizes yaw and painting anchors.
/// The original handles belong only to the cut operation and its undo.
pub(crate) fn copied(rows: &[Snapshot], minimum: Point) -> Result<Vec<Snapshot>> {
    rows.iter()
        .map(|row| row.transformed(minimum, minimum, Transform::default()))
        .collect()
}

/// Stack and revolve may repeat a small source millions of times. Limit
/// the complete request, including each repeated payload, before editing.
pub(crate) fn check_repetitions(rows: &[Snapshot], copies: usize) -> Result<()> {
    let bytes = rows
        .iter()
        .map(|row| 56 + row.tag.len() + usize::from(row.rider_count != 0) * 4)
        .sum::<usize>();
    let members = rows
        .iter()
        .map(|row| 1 + usize::from(row.rider_count))
        .sum::<usize>();
    if members.saturating_mul(copies) > MAX_COUNT || bytes.saturating_mul(copies) > BUDGET {
        return Err(Error::message("Clipboard entity limit exceeded."));
    }
    Ok(())
}

impl Snapshot {
    /// ExtentEntityCopy pivots around the center of the origin block. Treat
    /// the facing direction as a vector, without translating either endpoint.
    fn transformed(&self, from: Point, to: Point, transform: Transform) -> Result<Self> {
        let placement =
            super::entity_tags::transform_tag(&self.tag, from, to, transform, self.position)?;
        let position = placement
            .tile
            .map_or(self.position, |tile| tile.map(|v| v + 0.5));
        let offset = if placement.tile.is_some() { 0.5 } else { 0. };
        let center = |p: Point| [p.x, p.y, p.z].map(|n| f64::from(n) + 0.5);
        let (start, end) = (center(from), center(to));
        let delta = std::array::from_fn(|i| position[i] - start[i]);
        let relative = transform.vector(delta);
        let position = std::array::from_fn(|i| end[i] + (relative[i] - offset));
        let facing =
            crate::util::location::Location::new((), position).with_angles(self.yaw, self.pitch);
        let direction = if transform == Transform::default() {
            facing.direction()
        } else {
            // AffineTransform.apply adds the translation component even
            // for a pure rotation. Adding +0.0 normalizes signed zero before
            // subtracting the transformed origin and normalizing the vector.
            let direction = transform.vector(facing.direction());
            crate::util::direction::normalize(direction.map(|v| v + 0.0))
        };
        let target = facing.with_direction(direction);
        Ok(Snapshot {
            key: None,
            riders: Box::default(),
            rider_count: self.rider_count,
            incomplete: false,
            position,
            yaw: target.yaw(),
            pitch: target.pitch(),
            tag: placement.tag,
        })
    }

    fn write(&self, out: &mut Vec<u8>) {
        for value in self.position {
            out.extend(value.to_be_bytes());
        }
        out.extend(self.yaw.to_be_bytes());
        out.extend(self.pitch.to_be_bytes());
        if self.rider_count != 0 {
            out.extend((-1 - i32::from(self.rider_count)).to_be_bytes());
        }
        out.extend((self.tag.len() as u32).to_be_bytes());
        out.extend(self.tag.iter());
    }
}

/// A schematic can be re-saved or transformed without treating anything it
/// supplied as a live entity. Only the imports module may promote it after checking
/// and sanitizing every member of the detached group.
#[derive(Clone)]
pub(crate) struct Stored(Snapshot);

impl Stored {
    pub(super) fn new(position: [f64; 3], [yaw, pitch]: [f32; 2], tag: Arc<[u8]>) -> Self {
        Self(Snapshot {
            key: None,
            riders: Box::default(),
            rider_count: 0,
            incomplete: false,
            position,
            yaw,
            pitch,
            tag,
        })
    }
    pub(super) fn raw(&self) -> ([f64; 3], [f32; 2], &[u8]) {
        (self.0.position, [self.0.yaw, self.0.pitch], &self.0.tag)
    }

    pub(super) fn from_clipboard(
        file: &[Self],
        live: &[Snapshot],
        origin: Point,
        transform: Transform,
    ) -> Result<Vec<Self>> {
        file.iter()
            .map(|row| &row.0)
            .chain(live)
            .map(|entry| {
                if transform == Transform::default() {
                    Ok(Self::new(
                        entry.position,
                        [entry.yaw, entry.pitch],
                        Arc::clone(&entry.tag),
                    ))
                } else {
                    entry.transformed(origin, origin, transform).map(Self)
                }
            })
            .collect()
    }
}

pub(crate) struct Changes {
    spawn: bool,
    rows: Vec<Snapshot>,
    // A confirmed mutation since the last completed undo, including the
    // committed prefix of a redo interrupted by a game-side callback.
    recorded: bool,
}

impl Changes {
    pub(crate) fn created_roots(&self, undo: bool) -> usize {
        if self.spawn != undo {
            self.rows.len()
        } else {
            0
        }
    }

    pub(crate) fn cut(rows: &[Snapshot]) -> Self {
        Self {
            recorded: false,
            spawn: false,
            rows: rows.to_vec(),
        }
    }

    pub(crate) fn paste(
        rows: &[Snapshot],
        from: Point,
        to: Point,
        transform: Transform,
    ) -> Result<Self> {
        Ok(Self {
            recorded: false,
            spawn: true,
            rows: rows
                .iter()
                .map(|row| row.transformed(from, to, transform))
                .collect::<Result<Vec<_>>>()?,
        })
    }

    pub(crate) fn bytes(&self) -> usize {
        self.rows.capacity() * size_of::<Snapshot>()
            + self
                .rows
                .iter()
                .map(|row| row.tag.len() + size_of_val(&*row.riders))
                .sum::<usize>()
    }

    pub(crate) fn is_recorded(&self) -> bool {
        self.recorded
    }

    pub(crate) fn finish_undo(&mut self) {
        self.recorded = false;
    }

    pub(crate) fn commit(&mut self, source: &mut Context) -> Result<usize> {
        self.apply(source, false, true)
    }

    pub(crate) fn replay(&mut self, source: &mut Context, redo: bool) -> Result<()> {
        self.apply(source, !redo, false).map(|_| ())
    }

    fn apply(&mut self, source: &mut Context, undo: bool, initial: bool) -> Result<usize> {
        self.apply_with(undo, initial, |create, bytes| {
            Ok(source.with_level_java(|java, level| Self::send(java, level, create, bytes))?)
        })
    }

    pub(crate) fn replay_java<'a>(
        &mut self,
        java: &mut Java<'_, 'a>,
        level: &JObject<'a>,
        redo: bool,
    ) -> Result<()> {
        self.apply_with(!redo, false, |create, bytes| {
            Ok(Self::send(java, level, create, bytes)?)
        })?;
        Ok(())
    }

    fn send<'a>(
        java: &mut Java<'_, 'a>,
        level: &JObject<'a>,
        create: bool,
        bytes: &[u8],
    ) -> fabric::Result<Vec<u8>> {
        let data = java.env.byte_array_from_slice(bytes)?;
        let result = change(java, level, create, &data)?;
        let output = java.env.cast_local::<JByteArray>(result)?;
        java.env.convert_byte_array(&output)
    }

    fn apply_with(
        &mut self,
        undo: bool,
        initial: bool,
        mut send: impl FnMut(bool, &[u8]) -> Result<Vec<u8>>,
    ) -> Result<usize> {
        let create = self.spawn != undo;
        // A mod can interrupt insertion of a vehicle between two passengers.
        // Remove only this operation's survivors before attempting a replay.
        if create && self.rows.iter().any(|row| row.incomplete) {
            self.transfer(false, undo, false, true, &mut send)?;
        }
        self.transfer(create, undo, initial, false, &mut send)
    }

    fn transfer(
        &mut self,
        create: bool,
        undo: bool,
        initial: bool,
        cleanup: bool,
        send: &mut impl FnMut(bool, &[u8]) -> Result<Vec<u8>>,
    ) -> Result<usize> {
        let (bytes, selected) = self.request(create, undo, cleanup)?;
        if bytes.is_empty() {
            return Ok(0);
        }
        let reply = send(create, &bytes)?;
        self.accept(&reply, &selected, create, initial)
    }

    fn request(&self, create: bool, undo: bool, cleanup: bool) -> Result<(Vec<u8>, Vec<usize>)> {
        let mut bytes = Vec::new();
        let mut selected = Vec::new();
        let mut members = 0;
        for i in 0..self.rows.len() {
            let index = if undo { self.rows.len() - 1 - i } else { i };
            let row = &self.rows[index];
            // A prior attempt may have completed part of this operation.
            if create == row.key.is_some() || cleanup && !row.incomplete {
                continue;
            }
            members += 1 + usize::from(row.rider_count);
            if members > MAX_COUNT {
                return Err(malformed());
            }
            if let Some(key) = row.key {
                if row.riders.len() != usize::from(row.rider_count) {
                    return Err(malformed());
                }
                bytes.extend(row.rider_count.to_be_bytes());
                bytes.extend(key);
                bytes.extend(row.riders.as_flattened());
            } else {
                row.write(&mut bytes);
            }
            selected.push(index);
        }
        if bytes.len() > BUDGET {
            return Err(malformed());
        }
        Ok((bytes, selected))
    }

    fn accept(
        &mut self,
        reply: &[u8],
        selected: &[usize],
        create: bool,
        initial: bool,
    ) -> Result<usize> {
        let result = self.confirm_rows(reply, selected, create, initial);
        if initial {
            // Keep confirmed writes in history even if the last reply was incomplete.
            self.rows.retain(|entry| entry.key.is_some() == create);
        }
        result.map(|()| self.rows.len())
    }

    fn confirm_rows(
        &mut self,
        mut reply: &[u8],
        selected: &[usize],
        create: bool,
        initial: bool,
    ) -> Result<()> {
        let mut refused = false;
        for &index in selected {
            let Some((&status, rest)) = reply.split_first() else {
                return Err(Error::message("Clipboard entity transfer interrupted."));
            };
            reply = rest;
            let row = &mut self.rows[index];
            match status {
                // An absent removal target is already gone. A refused spawn is
                // different: keep history on this edit, but accept later successes
                // so retry does not duplicate them.
                0 if !initial && !create => {
                    row.key = None;
                    row.riders = Box::default();
                    row.incomplete = false;
                }
                0 if !initial => refused = true,
                0 => {}
                1 | 2 if create => {
                    let live = take(&mut reply)?;
                    let riders = (0..row.rider_count)
                        .map(|_| take(&mut reply))
                        .collect::<Result<Box<[_]>>>()?;
                    row.key = Some(live);
                    row.riders = riders;
                    self.recorded = true;
                    row.incomplete = status == 2;
                    if row.incomplete {
                        return Err(Error::message(
                            "Clipboard entity group interrupted. Retry undo or redo.",
                        ));
                    }
                }
                1 | 2 => {
                    if row.key != Some(take(&mut reply)?) {
                        return Err(malformed());
                    }
                    row.key = None;
                    row.riders = Box::default();
                    self.recorded = true;
                    row.incomplete = false;
                    if status == 2 {
                        return Err(Error::message("Clipboard entity removal interrupted."));
                    }
                }
                _ => return Err(malformed()),
            }
        }
        if !reply.is_empty() {
            return Err(malformed());
        }
        if refused {
            return Err(Error::message(
                "Could not restore every clipboard entity. Retry undo or redo.",
            ));
        }
        Ok(())
    }
}

impl std::fmt::Debug for Changes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntityChanges")
            .field("spawn", &self.spawn)
            .field("count", &self.rows.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::CuboidRegion;

    fn sample(x: f64) -> Snapshot {
        Snapshot {
            position: [x, 1.25, 0.5],
            yaw: 0.,
            pitch: 0.,
            key: Some([1; 20]),
            riders: Box::default(),
            rider_count: 0,
            incomplete: false,
            tag: Arc::from([10u8, 0, 0, 0]),
        }
    }

    #[test]
    fn entity_paste_rejects_malformed_or_mixed_imports_before_edit() {
        use crate::extent::clipboard::BlockArrayClipboard;
        use fabric::server::blocks::StateId;

        let point = Point::new(0, 1, 0);
        let mut data = BlockArrayClipboard {
            selection: CuboidRegion::new(point, point).into(),
            origin: point,
            states: vec![StateId::from_raw(1).unwrap()],
            biomes: None,
            entities: Default::default(),
            occupants: Vec::new(),
            stored: Vec::new(),
        };
        assert!(data.entities_for_paste(true).unwrap().rows.is_empty());
        data.occupants.push(sample(0.5));
        let live = data.entities_for_paste(true).unwrap().rows;
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].key, Some([1; 20]));
        assert!(data.entities_for_paste(false).unwrap().rows.is_empty());

        let row = &data.occupants[0];
        data.stored.push(Stored::new(
            row.position,
            [row.yaw, row.pitch],
            Arc::clone(&row.tag),
        ));
        assert!(matches!(data.entities_for_paste(true), Err(Error::User(_))));
        assert_eq!(data.occupants[0].key, Some([1; 20]));
        data.occupants.clear();
        assert!(matches!(data.entities_for_paste(true), Err(Error::User(_))));
        assert!(data.entities_for_paste(false).unwrap().rows.is_empty());
        assert_eq!(data.stored[0].raw().0, [0.5, 1.25, 0.5]);
    }

    #[test]
    fn position_and_facing_rotate_about_the_center_and_never_duplicate_live_handles() {
        let before = sample(1.25);
        let r = before
            .transformed(
                Point::ZERO,
                Point::new(7, 0, 0),
                Transform::default().rotate(90., 0., 0.),
            )
            .unwrap();
        assert_eq!(r.position, [7.5, 1.25, 1.25]);
        assert_eq!(r.yaw, 90.);
        assert!(r.key.is_none());
        let reflected = before
            .transformed(
                Point::ZERO,
                Point::ZERO,
                Transform::default().flip(Point::EAST),
            )
            .unwrap();
        assert_eq!(reflected.position, [-0.25, 1.25, 0.5]);
        assert!(Arc::ptr_eq(&reflected.tag, &before.tag));
    }

    #[test]
    fn clipboard_records_have_no_source_identity_and_yaw_uses_a_positive_turn() {
        let mut original = sample(-1.25);
        original.yaw = -35.;
        let before = original.key;
        let clipboard = copied(std::slice::from_ref(&original), Point::new(-3, 0, 0)).unwrap();
        assert_eq!(clipboard[0].yaw, 325.);
        assert!(clipboard[0].key.is_none());
        assert_eq!(original.key, before);
        assert_eq!(original.yaw, -35.);
    }
    #[test]
    fn identity_preserves_the_sign_of_zero_pitch_before_rotation() {
        let mut source = sample(0.5);
        source.yaw = 45.;
        let at = Point::ZERO;
        let plain = source.transformed(at, at, Transform::default()).unwrap();
        assert_eq!(plain.pitch.to_bits(), 0);
        let turned = source
            .transformed(at, at, Transform::default().rotate(90., 0., 0.))
            .unwrap();
        assert_eq!(turned.yaw, 135.);
        assert_eq!(turned.pitch.to_bits(), (-0_f32).to_bits());
        source.yaw = 180.;
        let west = source
            .transformed(at, at, Transform::default().rotate(90., 0., 0.))
            .unwrap();
        assert_eq!((west.yaw, west.pitch.to_bits()), (270., (-0_f32).to_bits()));
    }

    #[test]
    fn a_short_history_reply_commits_only_successes_in_the_prefix() {
        let mut changes = Changes::cut(&[sample(0.5), sample(0.75), sample(1.25)]);
        let mut reply = vec![0, 1];
        reply.extend([1; 20]);
        assert!(changes.accept(&reply, &[0, 1, 2], false, true).is_err());
        assert!(changes.is_recorded());
        assert_eq!(changes.rows.len(), 1);
        assert_eq!(changes.rows[0].position[0], 0.75);
        assert!(changes.rows[0].key.is_none());
        let mut replacement = vec![1];
        replacement.extend([2; 20]);
        assert_eq!(changes.accept(&replacement, &[0], true, false).unwrap(), 1);
        assert_eq!(changes.rows[0].key, Some([2; 20]));
    }

    #[test]
    fn replay_retries_only_refused_spawns_and_removes_confirmed_identities() {
        for undo in [false, true] {
            let mut changes = Changes::cut(&[sample(0.5), sample(0.75), sample(1.25)]);
            changes.spawn = !undo;
            for row in &mut changes.rows {
                row.key = None;
            }
            let (_, order) = changes.request(true, undo, false).unwrap();
            let mut reply = vec![1];
            reply.extend([2; 20]);
            reply.extend([0, 1]);
            reply.extend([3; 20]);
            assert!(changes.accept(&reply, &order, true, false).is_err());
            let (wire, retry) = changes.request(true, undo, false).unwrap();
            assert_eq!(retry, [1]);
            let mut expected = Vec::new();
            changes.rows[1].write(&mut expected);
            assert_eq!(wire, expected);
            let mut done = vec![1];
            done.extend([4; 20]);
            changes.accept(&done, &retry, true, false).unwrap();
            assert!(changes.request(true, undo, false).unwrap().0.is_empty());
            let (keys, remove) = changes.request(false, !undo, false).unwrap();
            assert_eq!(
                keys,
                [3, 4, 2]
                    .map(|id| [[0, 0].as_slice(), &[id; 20]].concat())
                    .concat()
            );
            // A vanished target cannot authorize removal of its replacement.
            changes.accept(&[0, 0, 0], &remove, false, false).unwrap();
            assert!(changes.request(false, !undo, false).unwrap().0.is_empty());
        }
    }

    #[test]
    fn malformed_tail_does_not_discard_a_confirmed_cut_or_paste() {
        for create in [false, true] {
            for tail in [&[1, 2, 3][..], &[2]] {
                let mut changes = Changes::cut(&[sample(0.5), sample(0.75)]);
                if create {
                    for row in &mut changes.rows {
                        row.key = None;
                    }
                }
                let mut reply = vec![1];
                reply.extend([1; 20]);
                reply.extend(tail);
                assert!(changes.accept(&reply, &[0, 1], create, true).is_err());
                assert!(changes.is_recorded());
                assert_eq!(changes.rows.len(), 1);
                assert_eq!(changes.rows[0].position[0], 0.5);
                assert_eq!(changes.rows[0].key, create.then_some([1; 20]));
            }
        }
    }

    #[test]
    fn wrong_removal_identity_does_not_consume_a_history_handle() {
        for status in [1, 2] {
            let mut changes = Changes::cut(&[sample(0.5)]);
            let mut reply = vec![status];
            reply.extend([2; 20]);
            assert!(changes.accept(&reply, &[0], false, false).is_err());
            assert_eq!(
                changes.request(false, false, false).unwrap().0,
                [[0, 0].as_slice(), &[1; 20]].concat()
            );
        }
    }

    impl Changes {
        pub(crate) fn interrupted_redo() -> Self {
            let mut cut = Self::cut(&[sample(0.5), sample(0.75)]);
            let mut reply = vec![1];
            reply.extend([1; 20]);
            assert!(cut.accept(&reply, &[0, 1], false, false).is_err());
            assert_eq!(cut.request(false, false, false).unwrap().1, [1]);
            cut
        }
    }

    #[test]
    fn both_transports_skip_successful_replays_after_refusal_or_short_reply() {
        let mut cut = Changes::cut(&[sample(0.5), sample(0.75)]);
        for item in &mut cut.rows {
            item.key = None;
        }
        let mut expected = Vec::new();
        cut.rows[0].write(&mut expected);
        let mut reversed = Vec::new();
        cut.rows[1].write(&mut reversed);
        reversed.extend_from_slice(&expected);
        let success = |id: u8| [&[1][..], &[id; 20]].concat();
        assert!(
            cut.apply_with(true, false, |create, bytes| {
                assert!(create);
                assert_eq!(bytes, reversed);
                let mut reply = success(2);
                reply.push(0);
                Ok(reply)
            })
            .is_err()
        );
        cut.apply_with(true, false, |create, bytes| {
            assert!(create);
            assert_eq!(bytes, expected);
            Ok(success(3))
        })
        .unwrap();
        cut.finish_undo();
        assert!(
            cut.apply_with(false, false, |create, bytes| {
                assert!(!create);
                assert_eq!(bytes.len(), 44);
                assert_eq!(&bytes[2..22], &[3; 20]);
                Ok(success(3))
            })
            .is_err()
        );
        assert!(cut.is_recorded());
        cut.apply_with(false, false, |create, bytes| {
            assert!(!create);
            assert_eq!(bytes.len(), 22);
            assert_eq!(&bytes[2..], &[2; 20]);
            Ok(success(2))
        })
        .unwrap();
        cut.apply_with(false, false, |_, _| panic!("duplicate replay"))
            .unwrap();
    }

    #[test]
    fn late_removal_failure_records_the_cut_and_skips_the_completed_row_on_retry() {
        let mut rows = [sample(0.5), sample(0.75)];
        rows[1].key = Some([2; 20]);
        let mut reply = vec![2];
        reply.extend([1; 20]);
        let mut cut = Changes::cut(&rows);
        assert!(cut.accept(&reply, &[0, 1], false, true).is_err());
        assert!(cut.is_recorded());
        assert_eq!(cut.rows.len(), 1);
        assert_eq!(cut.rows[0].position[0], 0.5);
        assert_eq!(cut.request(true, true, false).unwrap().1, [0]);

        let mut redo = Changes::cut(&rows);
        assert!(redo.accept(&reply, &[0, 1], false, false).is_err());
        assert_eq!(redo.request(false, false, false).unwrap().1, [1]);
        assert!(redo.accept(&reply, &[1], false, false).is_err());
        assert_eq!(redo.rows[1].key, Some([2; 20]));
    }

    #[test]
    fn mounted_groups_only_block_exactly_selected_vehicles() {
        let region = Selection::from(CuboidRegion::new(Point::new(0, 1, 0), Point::new(0, 1, 0)));
        let marker = |x| {
            let mut bytes = vec![1; 20];
            sample(x).write(&mut bytes);
            bytes.truncate(52);
            bytes.extend(u32::MAX.to_be_bytes());
            bytes
        };
        let mut bytes = marker(1.5);
        bytes.extend([1; 20]);
        sample(0.5).write(&mut bytes);
        assert_eq!(decode(&bytes, &region).unwrap().len(), 1);
        bytes.extend(marker(0.5));
        assert!(decode(&bytes, &region).is_err());
    }

    #[test]
    fn refused_removal_keeps_the_live_identity_for_retry() {
        let mut changes = Changes::cut(&[sample(0.5)]);
        assert!(changes.accept(&[], &[0], false, false).is_err());
        assert_eq!(changes.rows[0].key, Some([1; 20]));
    }

    #[test]
    fn partial_group_replay_cleans_only_its_members_before_retry() {
        let mut rows = [sample(0.5), sample(0.75)];
        rows[1].rider_count = 2;
        for row in &mut rows {
            row.key = None;
        }
        let mut edit = Changes::cut(&rows);
        edit.spawn = true;
        let mut response = vec![1];
        response.extend([1; 20]);
        response.push(2);
        response.extend([[2; 20], [3; 20], [4; 20]].as_flattened());
        assert!(edit.accept(&response, &[0, 1], true, false).is_err());
        let (wire, cleanup) = edit.request(false, false, true).unwrap();
        assert_eq!(cleanup, [1]);
        assert_eq!(&wire[0..2], &2_u16.to_be_bytes());
        assert_eq!(&wire[2..], &response[22..]);
        assert!(edit.accept(&[], &cleanup, false, false).is_err());
        assert_eq!(edit.request(false, false, true).unwrap().0, wire);
        let mut removed = vec![1];
        removed.extend([2; 20]);
        edit.accept(&removed, &cleanup, false, false).unwrap();
        assert_eq!(edit.request(true, false, false).unwrap().1, [1]);
        let mut added = vec![1];
        added.extend([[5; 20], [6; 20], [7; 20]].as_flattened());
        assert!(edit.accept(&added[..60], &[1], true, false).is_err());
        assert!(edit.rows[1].key.is_none());
        edit.accept(&added, &[1], true, false).unwrap();
        let (wire, order) = edit.request(false, true, false).unwrap();
        assert_eq!(order, [1, 0]);
        assert_eq!(&wire[2..62], &added[1..]);
        assert_eq!(&wire[64..], &[1; 20]);
    }

    #[test]
    fn mounted_members_count_toward_limits_without_gaining_source_handles() {
        let mut vehicle = sample(0.5);
        vehicle.rider_count = 3;
        let mut input = vec![1; 20];
        vehicle.write(&mut input);
        let region = Selection::from(CuboidRegion::new(Point::new(0, 1, 0), Point::new(0, 1, 0)));
        let rows = decode(&input, &region).unwrap();
        assert_eq!(rows[0].rider_count, 3);
        assert!(check_repetitions(&rows, MAX_COUNT / 4).is_ok());
        assert!(check_repetitions(&rows, MAX_COUNT / 4 + 1).is_err());
        assert!(Changes::cut(&rows).request(false, false, false).is_err());
        input[52..56].copy_from_slice(&i32::MIN.to_be_bytes());
        assert!(decode(&input, &region).is_err());
    }

    #[test]
    fn repetitions_are_checked_before_writes() {
        assert!(check_repetitions(&[sample(0.0)], MAX_COUNT).is_ok());
        assert!(check_repetitions(&[sample(0.0)], MAX_COUNT + 1).is_err());
        assert!(check_repetitions(&[sample(0.0)], usize::MAX).is_err());
        let mut large = sample(0.);
        large.tag = vec![0; 8192].into();
        assert!(check_repetitions(&[large], 512).is_err());
        assert!(check_repetitions(&[], usize::MAX).is_ok());
    }
    #[test]
    fn captures_filter_block_positions_and_reject_partial_records() {
        let region = Selection::from(CuboidRegion::new(Point::new(-1, 1, 0), Point::new(0, 1, 0)));
        let mut bytes = Vec::new();
        for x in [-1.01, -1., 0.999, 1.] {
            bytes.extend([1; 20]);
            sample(x).write(&mut bytes);
        }
        let rows = decode(&bytes, &region).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].position[0], -1.);
        assert_eq!(rows[1].position[0], 0.999);
        for end in 1..60 {
            assert!(decode(&bytes[..end], &region).is_err());
        }
    }
}
