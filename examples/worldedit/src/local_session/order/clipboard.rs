// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! JVM clipboard aliases are watched only while they refer to the active
//! command copy. No JNI handles or strong references to old copies survive.
mod objects;

use super::SESSIONS;
use crate::{
    extent::clipboard::{BlockArrayClipboard, ClipboardHolder},
    local_session::{Actor, existing, for_actor},
    math::transform::Transform,
};
use fabric::{
    java::{JObject, Java},
    server::commands::Context,
};
use objects::Layout;
use std::{
    cell::RefCell,
    sync::{
        Arc, Weak,
        atomic::{AtomicI64, Ordering},
    },
};

#[derive(Default)]
enum Change {
    #[default]
    None,
    Clear,
    Replace(ClipboardHolder),
}
struct View {
    data: Weak<BlockArrayClipboard>,
    generation: i64,
    transform: Transform,
    active: bool,
}
impl View {
    fn new(clip: &ClipboardHolder, active: bool) -> Option<Self> {
        static NEXT: AtomicI64 = AtomicI64::new(1);
        let generation = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()?;
        Some(Self {
            data: Arc::downgrade(&clip.data),
            generation,
            transform: clip.transform,
            active,
        })
    }
    fn owns(&self, clip: &ClipboardHolder) -> bool {
        self.data.ptr_eq(&Arc::downgrade(&clip.data))
    }
}

#[derive(Default)]
pub(in crate::local_session) struct Scope {
    pending: RefCell<Change>,
    view: RefCell<Option<View>>,
}

impl Scope {
    // Only the active alias for this exact native copy can submit changes.
    fn watched(&self, actor: &Actor, expected: i64) -> Option<ClipboardHolder> {
        let current = actor
            .current
            .as_ref()
            .and_then(|name| actor.worlds.get(name))
            .and_then(|state| state.clipboard.as_ref());
        let view = self.view.borrow();
        let view = view
            .as_ref()
            .filter(|v| v.active && v.generation == expected)?;
        self.read(current, |clip| view.owns(clip).then(|| clip.clone()))?
    }
    fn install(&self, clip: ClipboardHolder) -> i64 {
        let Some(view) = View::new(&clip, true) else {
            return UNSUPPORTED;
        };
        let generation = view.generation;
        self.pending.replace(Change::Replace(clip));
        self.view.replace(Some(view));
        generation
    }

    pub(super) fn retire(&self) {
        self.view.take();
        self.pending.replace(Change::Clear);
    }
    pub(super) fn sync(&self, target: &mut Option<ClipboardHolder>) {
        match self.pending.take() {
            Change::None => {}
            Change::Clear => *target = None,
            Change::Replace(data) => *target = Some(data),
        }
    }
    pub(in crate::local_session) fn read<R>(
        &self,
        state: Option<&ClipboardHolder>,
        read: impl FnOnce(&ClipboardHolder) -> R,
    ) -> Option<R> {
        match &*self.pending.borrow() {
            Change::None => state.map(read),
            Change::Clear => None,
            Change::Replace(data) => Some(read(data)),
        }
    }
}

fn key(identity: &[u8]) -> Option<&str> {
    str::from_utf8(identity)
        .ok()
        .filter(|name| !name.is_empty())
}

const BUSY: i64 = -1;
const UNSUPPORTED: i64 = -2;

// Positive results identify one immutable copy. Header contains both
// corners, the origin, and the exact number of cells needed by download.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionClipboards", abi = "panama")]
fn describe(identity: &[u8], header: &mut [i32], matrix: &mut [f64]) -> i64 {
    if header.len() != 14 || matrix.len() != 12 {
        return UNSUPPORTED;
    }
    let Some(key) = key(identity) else {
        return UNSUPPORTED;
    };
    let Some(owner) = existing(key) else {
        return 0;
    };
    let Ok(actor) = owner.try_borrow() else {
        return BUSY;
    };
    let scope = &actor.policy.clipboard;
    let state = actor
        .current
        .as_ref()
        .and_then(|id| actor.worlds.get(id))
        .and_then(|state| state.clipboard.as_ref());
    scope
        .read(state, |clip| {
            let Some(layout) = Layout::for_clip(clip) else {
                return UNSUPPORTED;
            };
            let mut view = scope.view.borrow_mut();
            if !view.as_ref().is_some_and(|v| v.owns(clip)) {
                *view = View::new(clip, false);
            }
            let Some(view) = view.as_mut() else {
                return UNSUPPORTED;
            };
            let Some([keys, tags, entities]) = layout.sizes(clip) else {
                return UNSUPPORTED;
            };
            header[10] = keys as i32;
            header[11] = tags as i32;
            header[12] = entities as i32;
            header[13] = i32::from(!clip.archive.is_empty());
            layout.header(&mut header[..9]);
            header[9] = layout.len() as i32;
            objects::coefficients(clip.transform, matrix);
            view.transform = clip.transform;
            view.generation
        })
        .unwrap_or(0)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionClipboards", abi = "panama")]
fn download(
    identity: &[u8],
    generation: i64,
    output: &mut [i32],
    keys: &mut [u8],
    tags: &mut [u8],
) -> i32 {
    let Some(key) = key(identity) else {
        return 0;
    };
    let Some(owner) = existing(key) else {
        return 0;
    };
    let Ok(actor) = owner.try_borrow() else {
        return 0;
    };
    let scope = &actor.policy.clipboard;
    let state = actor
        .current
        .as_ref()
        .and_then(|id| actor.worlds.get(id))
        .and_then(|state| state.clipboard.as_ref());
    scope
        .read(state, |clip| {
            let mut view = scope.view.borrow_mut();
            let Some(view) = view
                .as_mut()
                .filter(|v| v.generation == generation && v.owns(clip))
            else {
                return 0;
            };
            let Some(layout) = Layout::for_clip(clip) else {
                return 0;
            };
            let count = layout.download(clip, output, keys, tags);
            if count > 0 {
                view.active = true;
            }
            count
        })
        .unwrap_or(0)
}

fn imported_transform(previous: Option<&ClipboardHolder>, matrix: &[f64]) -> Option<Transform> {
    // A command can produce oblique rotations. Preserve the actual command
    // basis verbatim when refreshing this exact holder. New JVM transforms
    // still require a signed axis permutation. Never round a nearly equal matrix.
    let unchanged = previous.and_then(|old| {
        let mut current = [0.; 12];
        objects::coefficients(old.transform, &mut current);
        (matrix == current).then_some(old.transform)
    });
    unchanged.or_else(|| objects::orientation(matrix))
}

/// The JVM revision is unchanged. Keep both shared payloads and issue a
/// fresh generation, so delayed uploads cannot overwrite the new basis.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionClipboards", abi = "panama")]
fn orient(identity: &[u8], expected: i64, matrix: &[f64]) -> i64 {
    let Some(key) = key(identity) else {
        return UNSUPPORTED;
    };
    let Some(owner) = existing(key) else {
        return BUSY;
    };
    let Ok(actor) = owner.try_borrow_mut() else {
        return BUSY;
    };
    let scope = &actor.policy.clipboard;
    let Some(mut clip) = scope.watched(&actor, expected) else {
        return BUSY;
    };
    let Some(transform) = imported_transform(Some(&clip), matrix) else {
        return UNSUPPORTED;
    };
    clip.transform = transform;
    scope.install(clip)
}

// expected == 0 is an explicit LocalSession setter. A delayed refresh
// must prove that the caller still owns the current, unchanged generation.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SessionClipboards", abi = "panama")]
fn upload(
    identity: &[u8],
    expected: i64,
    fields: &[i32],
    matrix: &[f64],
    ids: &[i32],
    keys: &[u8],
    tags: &[u8],
) -> i64 {
    let Some(key) = key(identity) else {
        return UNSUPPORTED;
    };
    let owner = if expected == 0 {
        for_actor(key.to_owned())
    } else {
        let Some(owner) = existing(key) else {
            return BUSY;
        };
        owner
    };
    let Ok(actor) = owner.try_borrow_mut() else {
        return BUSY;
    };
    let scope = &actor.policy.clipboard;
    if expected == 0
        && fields.is_empty()
        && matrix.is_empty()
        && ids.is_empty()
        && keys.is_empty()
        && tags.is_empty()
    {
        scope.retire();
        return 0;
    }
    let Some((fields, edits)) = fields.split_at_checked(10) else {
        return UNSUPPORTED;
    };
    let Some((&split, fields)) = fields.split_last() else {
        return UNSUPPORTED;
    };
    let previous = if expected != 0 {
        let Some(clip) = scope.watched(&actor, expected) else {
            return BUSY;
        };
        Some(clip)
    } else {
        None
    };
    let (blocks, entities) = if split == -1 && previous.is_some() {
        (tags, None)
    } else {
        let Some((blocks, rest)) = tags.split_at_checked(split as usize) else {
            return UNSUPPORTED;
        };
        (blocks, Some(rest))
    };
    let Some(layout) = Layout::read(fields) else {
        return UNSUPPORTED;
    };
    let Some(transform) = imported_transform(previous.as_ref(), matrix) else {
        return UNSUPPORTED;
    };
    let Some(mut clip) = layout.upload(ids, transform, keys, blocks) else {
        return UNSUPPORTED;
    };
    if let Some(old) = &previous {
        if layout.inherit(old, &mut clip, edits).is_none() {
            return UNSUPPORTED;
        }
    } else if !edits.is_empty() {
        return UNSUPPORTED;
    }
    let Some(data) = Arc::get_mut(&mut clip.data) else {
        return UNSUPPORTED;
    };
    if let Some(bytes) = entities {
        let Some(records) = crate::extent::entities::session::read(bytes) else {
            return UNSUPPORTED;
        };
        data.stored = records;
    } else if let Some(previous) = previous {
        // Unmodified entities in a refreshed alias retain the native source
        // and rider topology. Never promote Java-supplied bytes to live rows.
        if previous.data.selection.bounds != data.selection.bounds {
            return UNSUPPORTED;
        }
        data.stored.clone_from(&previous.data.stored);
        data.occupants.clone_from(&previous.data.occupants);
    }
    scope.install(clip)
}

#[fabric::java_method(
    class = "com.sk89q.worldedit.fabric.internal.FabricWorldEdit",
    name = "synchronizeClipboard",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;JZ)Z"
)]
fn synchronize(
    java: &mut Java,
    level: &JObject<'_>,
    identity: &str,
    generation: i64,
    after: bool,
) -> fabric::Result<bool> {
}

// Only observed JVM copies need a revision check. Never hold an actor
// borrow or a session-map borrow across the platform callback.
pub(crate) fn refresh(source: &mut Context, key: &str) -> fabric::Result<bool> {
    let generation = SESSIONS.with_borrow(|all| {
        let entry = all.get(key)?;
        let _idle = entry.actor.try_borrow_mut().ok()?;
        entry
            .policy
            .clipboard
            .view
            .borrow()
            .as_ref()
            .filter(|v| v.active)
            .map(|v| v.generation)
    });
    match generation {
        None => Ok(true),
        Some(id) => source.with_level_java(|java, level| synchronize(java, level, key, id, false)),
    }
}

pub(crate) fn changed(key: &str, clip: Option<&ClipboardHolder>) -> Option<i64> {
    SESSIONS.with_borrow(|all| {
        let entry = all.get(key)?;
        let mut watched = entry.policy.clipboard.view.borrow_mut();
        let view = watched.as_ref()?;
        let notify = view.active.then_some(view.generation);
        if let Some(current) = clip.filter(|c| view.owns(c)) {
            return notify.filter(|_| current.transform != view.transform);
        }
        watched.take();
        notify.map(|id| -id)
    })
}
pub(crate) fn publish(source: &mut Context, key: &str, id: i64) -> fabric::Result<()> {
    source.with_level_java(|java, level| synchronize(java, level, key, id, true))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_session::{clear, clipboard};

    const FRAME: [i32; 10] = [1, 2, 3, 2, 2, 3, 7, 8, 9, 0];
    const MATRIX: [f64; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];

    #[test]
    fn orient_keeps_storage_and_rejects_inactive_busy_or_stale_copies() {
        clear();
        let mut source = Layout::read(&FRAME[..9])
            .unwrap()
            .upload(&[0, 1], Transform::default(), &[], &[])
            .unwrap();
        Arc::make_mut(&mut source.archive).insert(0, vec![10, 0, 0, 0].into());
        let actor = for_actor("user".to_owned());
        actor
            .borrow()
            .policy
            .clipboard
            .pending
            .replace(Change::Replace(source.clone()));
        let initial = describe(b"user", &mut [0; 14], &mut [0.; 12]);
        assert!(initial > 0);
        let mut mirror = MATRIX;
        mirror[0] = -1.;
        assert_eq!(orient(b"user", initial, &mirror), BUSY);
        assert_eq!(download(b"user", initial, &mut [0; 2], &mut [], &mut []), 2);
        assert_eq!(orient(b"absent", initial, &mirror), BUSY);
        assert!(existing("absent").is_none());
        assert_eq!(orient(b"user", 0, &mirror), BUSY);
        {
            let _held = actor.borrow();
            assert_eq!(orient(b"user", initial, &mirror), BUSY);
        }
        let mut translated = mirror;
        translated[3] = 1.;
        assert_eq!(orient(b"user", initial, &translated), UNSUPPORTED);
        assert_eq!(orient(b"user", initial, &mirror[..11]), UNSUPPORTED);
        let id = orient(b"user", initial, &mirror);
        assert!(id > initial);
        let next = clipboard("user").unwrap();
        assert!(Arc::ptr_eq(&source.data, &next.data));
        assert!(Arc::ptr_eq(&source.archive, &next.archive));
        assert_eq!(next.transform, objects::orientation(&mirror).unwrap());
        assert_eq!(orient(b"user", initial, &MATRIX), BUSY);
        assert_eq!(
            upload(b"user", initial, &FRAME, &MATRIX, &[0, 1], &[], &[]),
            BUSY
        );
        let mut reflected = [0.; 12];
        assert_eq!(describe(b"user", &mut [0; 14], &mut reflected), id);
        assert_eq!(reflected, mirror);
        assert_eq!(upload(b"user", 0, &[], &[], &[], &[], &[]), 0);
        assert_eq!(orient(b"user", id, &mirror), BUSY);
        clear();
    }

    #[test]
    fn native_oblique_rotation_survives_only_the_matching_alias() {
        clear();
        let mut source = Layout::read(&FRAME[..9])
            .unwrap()
            .upload(&[0, 1], Transform::default(), &[], &[])
            .unwrap();
        let turn = Transform::default().rotate(45., 10., 0.);
        source.transform = turn;
        let actor = for_actor("user".to_owned());
        actor
            .borrow()
            .policy
            .clipboard
            .pending
            .replace(Change::Replace(source));
        let mut matrix = [0.; 12];
        let initial = describe(b"user", &mut [0; 14], &mut matrix);
        assert!(initial > 0);
        assert_eq!(download(b"user", initial, &mut [0; 2], &mut [], &mut []), 2);
        let write =
            |version, values: &[f64]| upload(b"user", version, &FRAME, values, &[1, 1], &[], &[]);
        let mut altered = matrix;
        altered[0] = altered[0].next_up();
        assert_eq!(orient(b"user", initial, &altered), UNSUPPORTED);
        let initial = orient(b"user", initial, &matrix);
        assert!(initial > 0);
        assert_eq!(write(initial, &altered), UNSUPPORTED);
        assert_eq!(write(0, &matrix), UNSUPPORTED);
        assert!(write(initial, &matrix) > initial);
        assert_eq!(clipboard("user").unwrap().transform, turn);
        assert_eq!(write(initial, &matrix), BUSY);
        clear();
    }

    #[test]
    fn archive_edits_are_generation_bound_and_never_enter_live_payloads() {
        clear();
        let layout = Layout::read(&FRAME[..9]).unwrap();
        let mut source = layout
            .upload(&[0, 1], Transform::default(), &[], &[])
            .unwrap();
        Arc::make_mut(&mut source.archive).insert(0, vec![10, 0, 0, 0].into());
        let actor = for_actor("user".to_owned());
        actor
            .borrow()
            .policy
            .clipboard
            .pending
            .replace(Change::Replace(source));
        let mut header = [0; 14];
        let initial = describe(b"user", &mut header, &mut [0.; 12]);
        assert!(initial > 0);
        assert_eq!(&header[11..], &[0, 0, 1]);
        let mut ids = [0; 2];
        assert_eq!(download(b"user", initial, &mut ids, &mut [], &mut []), 2);
        let mut fields = FRAME.to_vec();
        fields.push(0);
        assert_eq!(
            upload(b"user", 0, &fields, &MATRIX, &ids, &[], &[]),
            UNSUPPORTED
        );
        let next = upload(b"user", initial, &fields, &MATRIX, &ids, &[], &[]);
        assert!(next > initial);
        fields[10] = 1;
        assert_eq!(
            upload(b"user", initial, &fields, &MATRIX, &ids, &[], &[]),
            BUSY
        );
        assert_eq!(clipboard("user").unwrap().archive.len(), 1);
        assert!(upload(b"user", next, &fields, &MATRIX, &ids, &[], &[]) > next);
        assert!(clipboard("user").unwrap().archive.is_empty());
        clear();
    }

    #[test]
    fn entity_payloads_round_trip_without_adopting_runtime_handles() {
        clear();
        let tag = fastnbt::to_bytes(&std::collections::HashMap::from([(
            "id",
            "minecraft:armor_stand",
        )]))
        .unwrap();
        let mut bytes = Vec::new();
        for x in [1.2f64, 1.3] {
            for coordinate in [x, 2.25, 3.75] {
                bytes.extend(coordinate.to_be_bytes());
            }
            for angle in [-0_f32, 70.] {
                bytes.extend(angle.to_be_bytes());
            }
            bytes.extend((tag.len() as i32).to_be_bytes());
            bytes.extend(&tag);
        }
        let version = upload(b"user", 0, &FRAME, &MATRIX, &[0, 1], &[], &bytes);
        assert!(version > 0);
        let clip = clipboard("user").unwrap();
        assert_eq!(clip.data.stored.len(), 2);
        assert!(clip.data.occupants.is_empty());
        let mut copy = vec![0; bytes.len()];
        let mut ids = [-1; 2];
        assert_eq!(download(b"user", version, &mut ids, &mut [], &mut copy), 2);
        assert_eq!(copy, bytes);
        assert_eq!(
            upload(b"user", version, &FRAME, &MATRIX, &ids, &[], &bytes[1..]),
            UNSUPPORTED
        );
        let mut keep = FRAME;
        keep[9] = -1;
        assert_eq!(
            upload(b"user", 0, &keep, &MATRIX, &ids, &[], &[]),
            UNSUPPORTED
        );
        let next = upload(b"user", version, &keep, &MATRIX, &ids, &[], &[]);
        assert!(next > version);
        assert_eq!(clipboard("user").unwrap().data.stored.len(), 2);
        let remove = upload(b"user", next, &FRAME, &MATRIX, &ids, &[], &[]);
        assert!(remove > next);
        assert!(clipboard("user").unwrap().data.stored.is_empty());
        clear();
    }

    #[test]
    fn generation_and_actor_bound_transfers_are_atomic() {
        clear();
        let initial = upload(b"first", 0, &FRAME, &MATRIX, &[0, 2], &[], &[]);
        assert!(initial > 0);
        let mut header = [0; 14];
        let mut transform = [0.; 12];
        assert_eq!(describe(b"first", &mut header, &mut transform), initial);
        assert_eq!(&header[..9], &FRAME[..9]);
        assert_eq!(header[9], 2);
        assert_eq!(transform, MATRIX);
        assert_eq!(
            download(b"second", initial, &mut [9; 2], &mut [], &mut []),
            0
        );
        assert_eq!(
            upload(b"second", initial, &FRAME, &MATRIX, &[0, 2], &[], &[]),
            BUSY
        );
        let actor = existing("first").unwrap();
        let frozen = clipboard("first").unwrap();
        let mut short = [7];
        assert_eq!(
            download(b"first", initial, &mut short, &mut [], &mut []),
            -2
        );
        assert_eq!(short, [7]);
        {
            let mut actor = actor.borrow_mut();
            let _ = actor.in_world("overworld".into());
            assert_eq!(describe(b"first", &mut header, &mut transform), BUSY);
            assert_eq!(upload(b"first", 0, &[], &[], &[], &[], &[]), BUSY);
            actor.in_world("nether".into());
        }
        assert_eq!(
            upload(b"first", initial, &FRAME, &MATRIX, &[1, -1], &[], &[]),
            UNSUPPORTED
        );
        let mut ids = [0; 2];
        assert_eq!(download(b"first", initial, &mut ids, &mut [], &mut []), 2);
        assert_eq!(ids, [0, 2]);
        let next = upload(b"first", initial, &FRAME, &MATRIX, &[3, 4], &[], &[]);
        assert!(next > initial);
        assert_eq!(frozen.data.states[1].raw(), 2);
        assert_eq!(download(b"first", initial, &mut ids, &mut [], &mut []), 0);
        assert_eq!(
            upload(b"first", initial, &FRAME, &MATRIX, &[5, 6], &[], &[]),
            BUSY
        );
        assert_eq!(download(b"first", next, &mut ids, &mut [], &mut []), 2);
        assert_eq!(ids, [3, 4]);
        let mut owner = actor.borrow_mut();
        let state = owner.current_mut().unwrap();
        assert_eq!(changed("first", state.clipboard.as_ref()), None);
        let active = state.clipboard.as_mut().unwrap();
        active.transform = active.transform.rotate(90., 0., 0.);
        assert_eq!(changed("first", Some(active)), Some(next));
        super::super::reorder(b"first", -1);
        drop(owner);
        assert!(clipboard("first").is_none());
        assert_eq!(download(b"first", next, &mut ids, &mut [], &mut []), 0);
        assert_eq!(
            upload(b"first", next, &FRAME, &MATRIX, &ids, &[], &[]),
            BUSY
        );
        assert_eq!(describe(b"first", &mut header, &mut transform), 0);
        clear();
    }
}
