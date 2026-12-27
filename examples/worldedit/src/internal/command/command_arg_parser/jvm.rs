// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Bulk UTF-16 tokens for the lazy public JVM iterator.
use super::{Failure, keep_literal, needs_quotes, scan, write_quoted};

// Isolated surrogates, including both halves of a pair, are ordinary text
// to the lexer. No replacement glyph ever reaches output or diagnostics.
fn classify(unit: u16) -> char {
    char::from_u32(u32::from(unit)).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// Records contain original exclusive end and cooked length (complemented
/// for an unfinished quote). A negative end defers an error to that record.
/// Return zero to request more input if even the first token is incomplete.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ArgumentWindows", abi = "panama")]
fn read(input: &mut [u16], records: &mut [i32], last: bool, completions: bool) -> i32 {
    if i32::try_from(input.len()).is_err() || records.is_empty() || !records.len().is_multiple_of(2)
    {
        return -1;
    }
    let mut start = 0;
    let mut count = 0;
    for record in records.as_chunks_mut::<2>().0 {
        let tail = &mut input[start..];
        let chars = tail.iter().copied().map(classify).enumerate();
        let token = match scan(chars, tail.len(), completions) {
            Ok(token) if !last && token.end == tail.len() => break,
            Ok(token) => token,
            Err(Failure::TrailingEscape | Failure::Unterminated) if !last => break,
            Err(e) => {
                record.copy_from_slice(&match e {
                    Failure::TrailingEscape => [-1, 0],
                    Failure::InvalidEscape(at) => [-2, i32::from(tail[at])],
                    Failure::Unterminated => [-3, 0],
                    Failure::MissingSpace => [-4, 0],
                });
                return count + 1;
            }
        };
        let mut len = 0;
        if token.escapes {
            let mut keep = keep_literal(u16::from(b'\\'));
            for at in token.text {
                let unit = tail[at];
                if keep(unit) {
                    tail[len] = unit;
                    len += 1;
                }
            }
        } else {
            len = token.text.len();
            tail.copy_within(token.text, 0);
        }
        let end = start + token.end;
        record[0] = end as i32;
        record[1] = if token.unclosed {
            !(len as i32)
        } else {
            len as i32
        };
        count += 1;
        if end == input.len() {
            break;
        }
        // All Java whitespace separators are one UTF-16 unit.
        start = end + 1;
    }
    count
}

/// A zero delimiter selects automatic quoting. A zero return retains the
/// original Java String object. Invalid or undersized calls return -1.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ArgumentWindows", abi = "panama")]
fn encode(input: &[u16], output: &mut [u16], delimiter: i32) -> i32 {
    let quote = match delimiter {
        0 if !needs_quotes(input.iter().copied().map(classify)) => return 0,
        0 | 34 => u16::from(b'"'),
        39 => u16::from(b'\''),
        _ => return -1,
    };
    let mut written = 0;
    write_quoted(input.iter().copied(), quote, u16::from(b'\\'), |c| {
        if let Some(slot) = output.get_mut(written) {
            *slot = c;
        }
        written += 1;
    });
    if written > output.len() {
        -1
    } else {
        i32::try_from(written).unwrap_or(-1)
    }
}

// Standalone JVM clients can use the parser without starting Fabric.
// Stock resolves exception text only once a platform provides translation.
static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn activate() {
    ACTIVE.store(true, std::sync::atomic::Ordering::Release);
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.ArgumentWindows", abi = "panama")]
fn active() -> bool {
    ACTIVE.load(std::sync::atomic::Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_raw_units_and_defers_errors_until_their_record() {
        let mut input = [0xd812, 32, 39, 0xdfff, 92, 39, 39, 32, 92, 0xd844, 0xdc33];
        let mut out = [0; 6];
        assert_eq!(read(&mut input, &mut out, true, false), 3);
        assert_eq!(out, [1, 1, 7, 2, -2, 0xd844]);
        assert_eq!(input[0], 0xd812);
        assert_eq!(&input[2..4], &[0xdfff, 39]);
    }

    #[test]
    fn window_edges_preserve_lookahead_and_trailing_empty_tokens() {
        let mut out = [0; 8];
        for source in ["abc", "'a'", "'a", "\\", "\"x\\", ""] {
            for completions in [false, true] {
                let mut input: Vec<_> = source.encode_utf16().collect();
                let original = input.clone();
                assert_eq!(read(&mut input, &mut out, false, completions), 0);
                assert_eq!(input, original);
            }
        }
        assert_eq!(read(&mut [39, 97, 39, 98], &mut out, false, false), 1);
        assert_eq!(&out[..2], &[-4, 0]);
        assert_eq!(read(&mut [32, 32], &mut out, true, false), 3);
        assert_eq!(&out[..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(read(&mut [39, 97, 92], &mut out, true, true), 1);
        assert_eq!(&out[..2], &[3, !1]);
        assert_eq!(read(&mut [92], &mut out, true, false), 1);
        assert_eq!(&out[..2], &[-1, 0]);
        assert_eq!(read(&mut [39, 92], &mut out, true, false), 1);
        assert_eq!(&out[..2], &[-3, 0]);
    }

    #[test]
    fn encoding_and_capacity() {
        let mut out = [0; 10];
        assert_eq!(encode(&[0xd812, 0xa0], &mut out, 0), 0);
        assert_eq!(encode(&[0xd812, 32, 39, 92, 0xdfff], &mut out, 39), 9);
        assert_eq!(&out[..9], &[39, 0xd812, 32, 92, 39, 92, 92, 0xdfff, 39]);
        assert_eq!(encode(&[39, 92], &mut out[..5], 39), -1);
        assert_eq!(encode(&[], &mut out, 96), -1);
        assert_eq!(read(&mut [], &mut [], true, false), -1);
        assert_eq!(read(&mut [], &mut [0], true, false), -1);
        assert_eq!(read(&mut [32, 32], &mut [0; 2], true, false), 1);
    }
}
