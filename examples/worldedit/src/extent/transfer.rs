// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Private bulk transfers share sparse block entity framing. The caller
//! chooses the order of the state rows and validates them before editing.
use crate::{Error, Result, extent::schematic::nbt};
use std::sync::Arc;

const MAX_TAG: usize = 1 << 20;
const MAX_BYTES: usize = 4 << 20;

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    invalid: fn() -> Error,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8], invalid: fn() -> Error) -> Self {
        Self { bytes, invalid }
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        self.bytes.split_off(..n).ok_or_else(self.invalid)
    }

    pub fn remaining(self) -> &'a [u8] {
        self.bytes
    }

    pub fn int(&mut self) -> Result<i32> {
        Ok(i32::from_be_bytes(
            self.take(4)?.try_into().map_err(|_| (self.invalid)())?,
        ))
    }

    pub fn slot(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(
            self.take(2)?.try_into().map_err(|_| (self.invalid)())?,
        ))
    }

    pub fn tag_map(self, count: usize) -> Result<Tags> {
        tags(self.bytes, count).map_err(|_| (self.invalid)())
    }

    /// Fill private staging storage only. Discard it if a later row fails.
    pub fn tags(mut self, count: usize, mut store: impl FnMut(usize, Arc<[u8]>)) -> Result<()> {
        if self.bytes.len() > MAX_BYTES {
            return Err((self.invalid)());
        }
        let mut next = 0;
        while !self.bytes.is_empty() {
            let row = self.int()? as usize;
            let len = self.int()? as usize;
            if row < next || row >= count || len > MAX_TAG {
                return Err((self.invalid)());
            }
            let bytes = self.take(len)?;
            nbt::validate(bytes).map_err(|_| (self.invalid)())?;
            store(row, Arc::from(bytes));
            next = row + 1;
        }
        Ok(())
    }
}

pub(crate) type Tags = std::collections::BTreeMap<usize, Arc<[u8]>>;

fn invalid() -> Error {
    Error::message("Invalid block entity transfer.")
}

/// Each row contains an ascending, zero-based index and byte length (both
/// big-endian i32), then a complete uncompressed named compound. Keep its id
/// and all components. Producers detach x/y/z before crossing this boundary.
pub(crate) fn tags(bytes: &[u8], count: usize) -> Result<Tags> {
    tags_in_order(bytes, count, std::convert::identity)
}

/// Validate rows in wire order, then build just the destination index.
pub(crate) fn tags_in_order(
    bytes: &[u8],
    count: usize,
    position: impl Fn(usize) -> usize,
) -> Result<Tags> {
    let mut out = Tags::new();
    let mut valid = true;
    Reader::new(bytes, invalid).tags(count, |index, tag| {
        let target = position(index);
        valid &= target < count && out.insert(target, tag).is_none();
    })?;
    valid.then_some(out).ok_or_else(invalid)
}

pub(crate) fn encoded_size(tags: &Tags, count: usize) -> Result<usize> {
    let mut total = 0;
    for (&index, tag) in tags {
        if index >= count || index > i32::MAX as usize || tag.len() > MAX_TAG {
            return Err(invalid());
        }
        total += 8 + tag.len();
        if total > MAX_BYTES {
            return Err(invalid());
        }
    }
    Ok(total)
}

pub(crate) fn encode(tags: &Tags, count: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(encoded_size(tags, count)?);
    for (&index, tag) in tags {
        nbt::validate(tag).map_err(|_| invalid())?;
        write_record(&mut out, index, tag).map_err(|_| invalid())?;
    }
    Ok(out)
}

fn write_record(out: &mut impl std::io::Write, index: usize, tag: &[u8]) -> std::io::Result<()> {
    out.write_all(&(index as i32).to_be_bytes())?;
    out.write_all(&(tag.len() as i32).to_be_bytes())?;
    out.write_all(tag)
}

/// Write into the caller's exact block-tag slice. Only the sparse row
/// descriptors need sorting. Check the entire permutation and every NBT
/// root before exposing even the first byte to the shared destination.
pub(crate) fn write_in_order(
    tags: &Tags,
    count: usize,
    position: impl Fn(usize) -> usize,
    mut out: &mut [u8],
) -> Result<()> {
    if encoded_size(tags, count)? != out.len() {
        return Err(invalid());
    }
    let mut rows = Vec::with_capacity(tags.len());
    for (&index, tag) in tags {
        let target = position(index);
        if target >= count || target > i32::MAX as usize {
            return Err(invalid());
        }
        nbt::validate(tag).map_err(|_| invalid())?;
        rows.push((target, tag));
    }
    rows.sort_unstable_by_key(|&(index, _)| index);
    if rows.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(invalid());
    }
    for (index, tag) in rows {
        write_record(&mut out, index, tag).map_err(|_| invalid())?;
    }
    Ok(())
}

#[cfg(test)]
mod transfer_tests {
    use super::*;

    #[test]
    fn before_and_after_keep_their_own_sparse_ordinals() {
        let tag: Arc<[u8]> = Arc::from([10, 0, 0, 0]);
        let mut rows = Tags::from([(0, tag.clone()), (65535, tag)]);
        let raw = encode(&rows, 65536).unwrap();
        assert_eq!(raw.len(), encoded_size(&rows, 65536).unwrap());
        assert_eq!(tags(&raw, 65536).unwrap(), rows);
        assert!(tags(&raw, 65535).is_err());
        assert!(encoded_size(&rows, 65535).is_err());
        rows.insert(1, Arc::from([10, 0, 0, 0, 1]));
        assert!(encode(&rows, 65536).is_err());
        rows.insert(1, Arc::from(vec![0; MAX_TAG + 1]));
        assert!(encoded_size(&rows, 65536).is_err());
    }

    #[test]
    fn permuted_frames_match_sorted_encoding_and_fail_before_publication() {
        let tag: Arc<[u8]> = Arc::from([10, 0, 0, 0]);
        let mut rows = Tags::from([
            (0, tag.clone()),
            (127, tag.clone()),
            (128, tag.clone()),
            (65535, tag),
        ]);
        let reverse = |i| 65535 - i;
        let expected: Tags = rows
            .iter()
            .map(|(&i, tag)| (reverse(i), tag.clone()))
            .collect();
        let wire = encode(&expected, 65536).unwrap();
        let mut target = [0xab; 50];
        write_in_order(&rows, 65536, reverse, &mut target[1..49]).unwrap();
        assert_eq!(&target[1..49], wire);
        assert_eq!((target[0], target[49]), (0xab, 0xab));
        assert_eq!(tags_in_order(&wire, 65536, reverse).unwrap(), rows);
        assert!(tags_in_order(&wire, 65536, |_| 0).is_err());
        assert!(tags_in_order(&wire, 65536, |_| 65536).is_err());
        target.fill(0xab);
        assert!(write_in_order(&rows, 65536, reverse, &mut target[..47]).is_err());
        assert!(write_in_order(&rows, 65536, reverse, &mut target[..49]).is_err());
        assert!(write_in_order(&rows, 65536, |_| 0, &mut target[..48]).is_err());
        assert!(write_in_order(&rows, 65536, |_| 65536, &mut target[..48]).is_err());
        rows.insert(65535, Arc::from([10, 0, 0, 1]));
        assert!(write_in_order(&rows, 65536, reverse, &mut target[..48]).is_err());
        assert_eq!(target, [0xab; 50]);
        write_in_order(&Tags::new(), 0, std::convert::identity, &mut []).unwrap();
    }

    #[test]
    fn length_bound_counts_headers() {
        let tag: Arc<[u8]> = vec![0; MAX_TAG - 8].into();
        let mut rows: Tags = (0..4).map(|n| (n, tag.clone())).collect();
        assert_eq!(encoded_size(&rows, 5).unwrap(), MAX_BYTES);
        rows.insert(4, Arc::from([10, 0, 0, 0]));
        assert!(encoded_size(&rows, 5).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invalid() -> Error {
        Error::message("Test packet")
    }

    #[test]
    fn reject_overlapping_and_malformed_nbt_before_commit() {
        let row = |index: i32| [index.to_be_bytes(), 4_i32.to_be_bytes(), [10, 0, 0, 0]].concat();
        let valid = [row(0), row(2)].concat();
        let mut order = Vec::new();
        Reader::new(&valid, invalid)
            .tags(3, |index, tag| order.push((index, tag)))
            .unwrap();
        assert_eq!(order[0].0, 0);
        assert_eq!(order[1].0, 2);
        assert_eq!(&*order[1].1, [10, 0, 0, 0]);
        for data in [
            [row(0), row(0)].concat(),
            [row(2), row(1)].concat(),
            row(3),
            row(-1),
            valid[..23].to_vec(),
            vec![0; (4 << 20) + 1],
        ] {
            assert!(Reader::new(&data, invalid).tags(3, |_, _| {}).is_err());
        }
        let mut malformed = row(1);
        malformed[8] = 0;
        assert!(Reader::new(&malformed, invalid).tags(3, |_, _| {}).is_err());
    }
}
