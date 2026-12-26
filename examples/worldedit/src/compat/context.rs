// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Legacy command arrays stay on the JVM. Only their edges enter Rust.
use crate::command::context::quote_end;

/// The JVM supplies the first UTF-16 unit and the eligible closing unit
/// (zero for one-unit fields, -1 for empty, -2 for null). Replace each
/// span's first tail by its exclusive end, or zero for an unquoted field.
/// Report the offending index and distinguish an invalid tail encountered
/// inside a quoted span (-3) from a null standalone argument (-2).
#[fabric::java_export(class = "dev.rustfabric.worldedit.LegacyArguments", abi = "panama")]
fn spans(first: &[u16], tails: &mut [i32]) -> i32 {
    if first.len() != tails.len() || i32::try_from(first.len()).is_err() {
        return -2;
    }
    let mut i = 0;
    while i < first.len() {
        if tails[i] < -1 {
            return i as i32;
        }
        let fields = tails[i..]
            .iter()
            .enumerate()
            .map(|(j, &last)| (i + j, u16::try_from(last).ok()));
        match quote_end(first[i], fields) {
            Err(bad) => {
                tails[bad] = -3;
                return bad as i32;
            }
            Ok(Some(last)) => {
                tails[i] = (last + 1) as i32;
                i = last + 1;
            }
            Ok(None) => {
                tails[i] = 0;
                i += 1;
            }
        }
    }
    -1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_quotes_only_close_at_multi_unit_field_ends() {
        let mut edges = [0, 0, 39, -1, 0, 0, 34];
        assert_eq!(spans(&[39, 39, 98, 0, 97, 34, 97], &mut edges), -1);
        assert_eq!(edges, [3, 0, 39, 0, 0, 7, 34]);
        for bad in [-1, -2] {
            let mut tails = [0, bad];
            assert_eq!(spans(&[39, 0], &mut tails), 1);
            assert_eq!(tails[1], -3);
        }
        assert_eq!(spans(&[0], &mut [-2]), 0);
        assert_eq!(spans(&[0], &mut []), -2);
    }
}
