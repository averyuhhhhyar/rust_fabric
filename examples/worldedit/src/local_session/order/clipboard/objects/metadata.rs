// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! The biome slots follow the state IDs in the same array. Sparse block
//! entity indices refer to the state half, never the appended biome half.
use super::{Layout, Transform};
use crate::extent::entities::session;
use crate::extent::{biomes::BiomeVolume, clipboard::ClipboardHolder, transfer};
use fabric::server::biomes::Biome;
use std::{collections::HashSet, sync::Arc};

const KEY_LIMIT: usize = 1 << 20;
const PALETTE_LIMIT: usize = 65_536;

impl Layout {
    // X is contiguous in both layouts. Swap Y and Z without materializing
    // the bounding box or an index map for every cell.
    fn swap(self, index: usize, first: usize, second: usize) -> usize {
        let row = index / self.width;
        ((row % first) * second + row / first) * self.width + index % self.width
    }

    pub(in super::super) fn sizes(self, clip: &ClipboardHolder) -> Option<[usize; 3]> {
        let mut bytes = 0;
        if let Some(volume) = &clip.data.biomes {
            if volume.palette.is_empty()
                || volume.palette.len() > PALETTE_LIMIT
                || volume.cells.len() != self.len()
            {
                return None;
            }
            for key in &volume.palette {
                bytes += key.key().len() + 1;
                if bytes > KEY_LIMIT {
                    return None;
                }
            }
        }
        transfer::encoded_size(&clip.archive, self.len()).ok()?;
        Some([
            bytes,
            transfer::encoded_size(&clip.data.entities, self.len()).ok()?,
            session::size(&clip.data)?,
        ])
    }

    pub(in super::super) fn download(
        self,
        clip: &ClipboardHolder,
        output: &mut [i32],
        keys: &mut [u8],
        tags: &mut [u8],
    ) -> i32 {
        let Some([key_size, tag_size, entities]) = self.sizes(clip) else {
            return 0;
        };
        let n = self.len();
        let total = if key_size == 0 { n } else { 2 * n };
        if output.len() < total || keys.len() < key_size || tags.len() < tag_size + entities {
            return -(total as i32);
        }
        if clip.data.biomes.as_ref().is_some_and(|volume| {
            volume
                .cells
                .iter()
                .any(|&slot| slot as usize >= volume.palette.len())
        }) {
            return 0;
        }
        if transfer::write_in_order(
            &clip.data.entities,
            n,
            |i| self.swap(i, self.depth, self.height),
            &mut tags[..tag_size],
        )
        .is_err()
        {
            return 0;
        }
        if let Some(volume) = &clip.data.biomes {
            let mut cursor = 0;
            for biome in &volume.palette {
                let bytes = biome.key().as_bytes();
                keys[cursor..cursor + bytes.len()].copy_from_slice(bytes);
                cursor += bytes.len();
                keys[cursor] = b'\n';
                cursor += 1;
            }
            for (source, &slot) in volume.cells.iter().enumerate() {
                output[n + self.swap(source, self.depth, self.height)] = slot as i32;
            }
        }
        if session::write(&clip.data, &mut tags[tag_size..tag_size + entities]).is_err() {
            return 0;
        }
        self.export(clip, output);
        total as i32
    }

    /// The Java holder never receives obsolete or coordinate-bearing file
    /// records. It marks writes, including same-state replacements. Recover
    /// original payloads only for untouched cells of this exact generation.
    pub(in super::super) fn inherit(
        self,
        prior: &ClipboardHolder,
        next: &mut ClipboardHolder,
        edits: &[i32],
    ) -> Option<()> {
        if edits.is_empty() {
            return prior.archive.is_empty().then_some(());
        }
        let n = self.len();
        if edits.len() != n.div_ceil(32) || prior.data.selection.bounds != self.region {
            return None;
        }
        let changed = |i| {
            let index = self.swap(i, self.depth, self.height);
            edits[index / 32] & (1 << (index % 32)) != 0
        };
        let data = Arc::get_mut(&mut next.data)?;
        if data
            .states
            .iter()
            .zip(&prior.data.states)
            .enumerate()
            .any(|(i, (new, old))| new != old && !changed(i))
            || data.entities.keys().any(|&i| !changed(i))
        {
            return None;
        }
        for (&i, bytes) in &prior.data.entities {
            if !changed(i) {
                data.entities.insert(i, Arc::clone(bytes));
            }
        }
        transfer::encoded_size(&data.entities, n).ok()?;
        next.archive = if prior.archive.keys().any(|&i| changed(i)) {
            Arc::new(
                prior
                    .archive
                    .iter()
                    .filter(|&(&i, _)| !changed(i))
                    .map(|(&i, tag)| (i, Arc::clone(tag)))
                    .collect(),
            )
        } else {
            Arc::clone(&prior.archive)
        };
        Some(())
    }

    pub(in super::super) fn upload(
        self,
        input: &[i32],
        transform: Transform,
        keys: &[u8],
        tags: &[u8],
    ) -> Option<ClipboardHolder> {
        let n = self.len();
        if keys.len() > KEY_LIMIT || input.len() != if keys.is_empty() { n } else { 2 * n } {
            return None;
        }
        let (ids, slots) = input.split_at(n);
        let mut clip = self.import(ids, transform)?;
        let data = Arc::get_mut(&mut clip.data)?;
        if !keys.is_empty() {
            let raw = str::from_utf8(keys).ok()?.strip_suffix('\n')?;
            let mut palette = Vec::new();
            let mut seen = HashSet::new();
            for key in raw.split('\n') {
                if palette.len() >= PALETTE_LIMIT || !seen.insert(key) {
                    return None;
                }
                palette.push(Biome::from_key(key)?);
            }
            let cells = self
                .java_rows()
                .flat_map(|row| slots[row].iter())
                .map(|&slot| ((slot as usize) < palette.len()).then_some(slot as u32))
                .collect::<Option<Vec<_>>>()?;
            data.biomes = Some(Arc::new(BiomeVolume { palette, cells }));
        }
        data.entities =
            transfer::tags_in_order(tags, n, |i| self.swap(i, self.height, self.depth)).ok()?;
        Some(clip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archived_records_follow_only_unedited_cells_in_java_order() {
        let layout = Layout::read(&[1, 2, 3, 2, 4, 6, 5, 6, 7]).unwrap();
        let ids = [0; 24];
        let tags = [0, 0, 0, 4, 0, 0, 0, 4, 10, 0, 0, 0];
        let mut source = layout
            .upload(&ids, Transform::default(), &[], &tags)
            .unwrap();
        let stale: Arc<[u8]> = vec![10, 0, 0, 3, 0, 1, b'x', 0, 0, 0, 5, 0].into();
        Arc::make_mut(&mut source.archive).extend([(0, Arc::clone(&stale)), (16, stale)]);
        let mut next = layout.upload(&ids, Transform::default(), &[], &[]).unwrap();
        assert!(layout.inherit(&source, &mut next, &[]).is_none());
        layout.inherit(&source, &mut next, &[0]).unwrap();
        assert!(Arc::ptr_eq(&next.archive, &source.archive));
        assert!(Arc::ptr_eq(
            &next.data.entities[&16],
            &source.data.entities[&16]
        ));
        let mut changed = layout.upload(&ids, Transform::default(), &[], &[]).unwrap();
        layout.inherit(&source, &mut changed, &[1 << 4]).unwrap();
        assert!(changed.data.entities.is_empty());
        assert!(!changed.archive.contains_key(&16));
        assert!(changed.archive.contains_key(&0));
        assert!(source.archive.contains_key(&16));
        let mut injected = layout
            .upload(&ids, Transform::default(), &[], &tags)
            .unwrap();
        assert!(layout.inherit(&source, &mut injected, &[0]).is_none());
        let mut altered = ids;
        altered[4] = 1;
        let mut mismatch = layout
            .upload(&altered, Transform::default(), &[], &[])
            .unwrap();
        assert!(layout.inherit(&source, &mut mismatch, &[0]).is_none());
    }

    #[test]
    fn sparse_rows_transpose_in_both_directions_and_keep_the_payload() {
        let layout = Layout::read(&[0, 0, 0, 1, 2, 3, 0, 0, 0]).unwrap();
        let wire = [0_u8, 4, 6, 23]
            .map(|i| [0, 0, 0, i, 0, 0, 0, 8, 10, 0, 0, 1, 0, 0, i, 0])
            .concat();
        // Each named compound has one byte tag and a terminating end marker.
        let clip = layout
            .upload(&[0; 24], Transform::default(), &[], &wire)
            .unwrap();
        let mut target = vec![0xff; wire.len() + 1];
        assert_eq!(clip.data.entities[&16][6], 4);
        assert_eq!(clip.data.entities[&2][6], 6);
        assert_eq!(
            layout.download(&clip, &mut [0; 24], &mut [], &mut target),
            24
        );
        assert_eq!(target.pop(), Some(0xff));
        assert_eq!(target, wire);
    }

    #[test]
    fn asymmetric_biomes_and_sparse_block_entities_round_trip_without_aliasing() {
        let layout = Layout::read(&[1, 2, 3, 2, 4, 6, 5, 6, 7]).unwrap();
        let keys = b"minecraft:ocean\nother:grove\n";
        let mut input = [0; 48];
        input[24 + 4] = 1;
        let tags = [0, 0, 0, 4, 0, 0, 0, 4, 10, 0, 0, 0];
        let clip = layout
            .upload(&input, Transform::default(), keys, &tags)
            .unwrap();
        assert_eq!(clip.data.biomes.as_ref().unwrap().cells[16], 1);
        assert_eq!(&*clip.data.entities[&16], &[10, 0, 0, 0]);
        let mut cells = [-1; 48];
        let mut names = [0; b"minecraft:ocean\nother:grove\n".len()];
        let mut data = [0; 12];
        assert_eq!(
            layout.download(&clip, &mut cells, &mut names, &mut data[..11]),
            -48
        );
        assert_eq!(cells, [-1; 48]);
        assert_eq!(
            layout.download(&clip, &mut cells, &mut names, &mut data),
            48
        );
        assert_eq!(cells, input);
        assert_eq!(names, keys[..]);
        assert_eq!(data, tags);
        assert!(
            layout
                .upload(&input, Transform::default(), keys, &tags[..10])
                .is_none()
        );
        assert!(
            layout
                .upload(
                    &input,
                    Transform::default(),
                    b"minecraft:air\nminecraft:air\n",
                    &tags
                )
                .is_none()
        );
        input[24] = -1;
        assert!(
            layout
                .upload(&input, Transform::default(), keys, &tags)
                .is_none()
        );
    }
}
