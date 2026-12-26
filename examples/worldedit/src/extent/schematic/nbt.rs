// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Validate the binary framing before recursive Serde decoding. A single tiny
//! file can otherwise request a deep call stack or a huge list allocation.
use crate::{Error, Result};
use std::io::Read;

const DEPTH: usize = 64;
const TAGS: usize = 1 << 20;
pub(super) const BYTES: usize = 128 << 20;

pub(super) fn invalid() -> Error {
    Error::message("Malformed schematic data.")
}

pub(crate) fn validate(bytes: &[u8]) -> Result<()> {
    let mut input = Scan {
        data: bytes,
        remaining: TAGS,
    };
    if bytes.len() > BYTES || input.byte()? != 10 {
        return Err(invalid());
    }
    input.name()?;
    input.payload(10, 0)?;
    if !input.data.is_empty() {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn read<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    validate(bytes)?;
    let limits = fastnbt::DeOpts::new().max_seq_len(BYTES);
    fastnbt::from_bytes_with_opts(bytes, limits).map_err(|_| invalid())
}

struct Scan<'a> {
    data: &'a [u8],
    remaining: usize,
}

impl Scan<'_> {
    fn next<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut out = [0; N];
        self.data.read_exact(&mut out).map_err(|_| invalid())?;
        Ok(out)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.next::<1>()?[0])
    }

    fn count(&mut self) -> Result<usize> {
        usize::try_from(i32::from_be_bytes(self.next()?)).map_err(|_| invalid())
    }

    fn skip(&mut self, count: usize) -> Result<()> {
        self.data = self.data.get(count..).ok_or_else(invalid)?;
        Ok(())
    }

    fn name(&mut self) -> Result<()> {
        let n = u16::from_be_bytes(self.next()?) as usize;
        self.skip(n)
    }

    fn payload(&mut self, kind: u8, depth: usize) -> Result<()> {
        if depth >= DEPTH || self.remaining == 0 {
            return Err(invalid());
        }
        self.remaining -= 1;
        match kind {
            1 => self.skip(1),
            2 => self.skip(2),
            3 | 5 => self.skip(4),
            4 | 6 => self.skip(8),
            7 | 11 | 12 => {
                let width = match kind {
                    7 => 1,
                    11 => 4,
                    _ => 8,
                };
                let count = self.count()?.checked_mul(width).ok_or_else(invalid)?;
                self.skip(count)
            }
            8 => self.name(),
            9 => {
                let element = self.byte()?;
                let count = self.count()?;
                if count > self.remaining || element > 12 || (count > 0 && element == 0) {
                    return Err(invalid());
                }
                for _ in 0..count {
                    self.payload(element, depth + 1)?;
                }
                Ok(())
            }
            10 => loop {
                let child = self.byte()?;
                if child == 0 {
                    break Ok(());
                }
                self.name()?;
                self.payload(child, depth + 1)?;
            },
            _ => Err(invalid()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastnbt::Value;
    #[test]
    fn rejects_deep_compounds_truncated_arrays_and_oversized_lists() {
        let mut deep = [10, 0, 0].repeat(DEPTH + 1);
        deep.resize(deep.len() + DEPTH + 1, 0);
        assert!(read::<Value>(&deep).is_err());
        for payload in [
            &[7, 0, 0, 0, 0, 0, 3, 1, 2][..],
            &[11, 0, 0, 0x7f, 255, 255, 255],
            &[9, 0, 0, 10, 0, 17, 0, 0],
            &[9, 0, 0, 0, 0, 0, 0, 1],
        ] {
            let mut bytes = vec![10, 0, 0];
            bytes.extend(payload);
            bytes.push(0);
            assert!(read::<Value>(&bytes).is_err());
        }
    }
}
