// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Numeric arguments accepted by Java's Integer.parseInt and Byte.parseByte.

/// Parse a signed decimal with the same digit and overflow rules as Java.
/// Java reads UTF-16 units, so supplementary-plane digit symbols are invalid.
pub(crate) fn integer(input: &str) -> Option<i32> {
    if input.is_ascii() {
        return input.parse().ok();
    }
    i32::try_from(long(input)?).ok()
}

pub(crate) fn long(input: &str) -> Option<i64> {
    if input.is_ascii() {
        return input.parse().ok();
    }
    let digits = input.strip_prefix(['+', '-']).unwrap_or(input);
    if digits.is_empty() {
        return None;
    }
    // Accumulate negative values, which also allows the extra digit of MIN.
    let result = digits.encode_utf16().try_fold(0i64, |value, unit| {
        value
            .checked_mul(10)?
            .checked_sub(i64::from(decimal(unit)?))
    })?;
    if input.starts_with('-') {
        Some(result)
    } else {
        result.checked_neg()
    }
}

/// First code unit in each consecutive 0..9 group accepted by
/// Character.digit(char, 10) on the target JDK.
fn decimal(unit: u16) -> Option<i32> {
    const ZEROES: &[u16] = &[
        0x0030, 0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66,
        0x0ce6, 0x0d66, 0x0de6, 0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946,
        0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0,
        0xa9f0, 0xaa50, 0xabf0, 0xff10,
    ];
    let next = ZEROES.partition_point(|&base| base <= unit);
    let digit = unit - ZEROES[next.checked_sub(1)?];
    (digit < 10).then_some(i32::from(digit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_has_java_char_semantics_and_checked_signed_bounds() {
        for (text, n) in [
            ("-０", 0),
            ("-0", 0),
            ("+２７１", 271),
            ("१2٣", 123),
            ("२१४७४८३६४७", i32::MAX),
            ("-२१४७४८३६४८", i32::MIN),
        ] {
            assert_eq!(integer(text), Some(n), "{text}");
        }
        for text in [
            "",
            "-",
            "+",
            "- 2",
            " ４",
            "４ ",
            "2_7",
            "²",
            "𝟚",
            "−1",
            "२१४७४८३६४८",
            "-२१४७४८३६४९",
        ] {
            assert_eq!(integer(text), None, "{text}");
        }
        assert_eq!(
            (0..=u16::MAX).filter(|&c| decimal(c).is_some()).count(),
            370
        );
    }
}
