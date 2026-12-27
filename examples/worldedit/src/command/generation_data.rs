// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Decode the private Java generation plans before submitting any world edits.
//! Callers own their state layout. Both plans end with the same sparse NBT.
use crate::{Error, Result, extent::schematic::nbt};
use std::sync::Arc;

pub(super) struct Reader<'a> {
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

    /// Fill private staging storage only. Discard it if a later row fails.
    pub fn tags(mut self, count: usize, mut store: impl FnMut(usize, Arc<[u8]>)) -> Result<()> {
        if self.bytes.len() > 4 << 20 {
            return Err((self.invalid)());
        }
        let mut next = 0;
        while !self.bytes.is_empty() {
            let row = self.int()? as usize;
            let len = self.int()? as usize;
            if row < next || row >= count || len > 1 << 20 {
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
