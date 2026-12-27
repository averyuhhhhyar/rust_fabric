// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared lexical rules for command patterns and plugin factory adapters.
//! The latter carry offsets into the caller's original UTF-16 string.

use crate::util::numbers::integer;
use std::ops::Range;

pub(super) fn weighted_prefix(token: &str) -> Option<(&str, &str)> {
    let (digits, rest) = token.split_once('%')?;
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    (!whole.is_empty()
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit()))
    .then_some((digits, rest))
}

pub(super) fn multiline(token: &str) -> bool {
    token.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
}

/// Write a zero start for an unweighted term. A positive start with a missing
/// second field is an error when parsing but a valid completion request.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PatternTokens", abi = "panama")]
fn weight(raw: &[u16], span: &mut [i32]) -> f64 {
    let [start, end] = span else { return f64::NAN };
    let token = String::from_utf16_lossy(raw);
    let Some((digits, rest)) = weighted_prefix(&token).filter(|_| !multiline(&token)) else {
        *start = 0;
        *end = raw.len() as i32;
        return 1.;
    };
    let n = digits.len() + 1;
    let tail = rest.split_once('%').map_or(rest, |pair| pair.0);
    *start = n as i32;
    *end = (n + tail.encode_utf16().count()) as i32;
    digits.parse().expect("unsigned decimal weight")
}

#[derive(Debug, PartialEq)]
pub(super) enum OffsetError<'a> {
    Brackets,
    Coordinates,
    Number(usize, &'a str),
}

pub(super) fn clipboard(input: &str) -> Result<Option<[i32; 3]>, OffsetError<'_>> {
    use OffsetError::*;
    let (key, coords) = input
        .split_once('@')
        .map_or((input, None), |(key, value)| (key, Some(value)));
    if !key.eq_ignore_ascii_case("#copy") && !key.eq_ignore_ascii_case("#clipboard") {
        return Ok(None);
    }
    let Some(coords) = coords else {
        return Ok(Some([0; 3]));
    };
    // Match String.length and split(",", 0), including trailing commas.
    let body = coords
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .filter(|_| coords.encode_utf16().count() >= 7)
        .ok_or(Brackets)?;
    let mut fields = body.trim_end_matches(',').split(',');
    let (Some(x), Some(y), Some(z), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(Coordinates);
    };
    let mut result = [0; 3];
    let mut start = input.len() - body.len() - 1;
    for (slot, text) in result.iter_mut().zip([x, y, z]) {
        *slot = integer(text).ok_or(Number(start, text))?;
        start += text.len() + 1;
    }
    Ok(Some(result))
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.PatternTokens", abi = "panama")]
fn offset(raw: &[u16], xyz: &mut [i32]) -> i32 {
    if xyz.len() != 3 {
        return -4;
    }
    let input = String::from_utf16_lossy(raw);
    match clipboard(&input) {
        Ok(None) => 0,
        Ok(Some(point)) => {
            xyz.copy_from_slice(&point);
            1
        }
        Err(OffsetError::Brackets) => -1,
        Err(OffsetError::Coordinates) => -2,
        Err(OffsetError::Number(start, value)) => {
            xyz[0] = input[..start].encode_utf16().count() as i32;
            xyz[1] = xyz[0] + value.encode_utf16().count() as i32;
            -3
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum StateError {
    MissingBracket,
    EmptyState,
    MissingEquals,
    EmptyKey,
    EmptyValue,
    Duplicate(Range<usize>),
}

/// Keys and values are separated by ASCII punctuation, so commands can
/// slice the original UTF-8 bytes and JVM callers can use code units.
pub(super) fn fields<T: From<u8> + PartialEq>(
    raw: &[T],
    mut add: impl FnMut(Range<usize>, Range<usize>) -> bool,
) -> Result<(), StateError> {
    use StateError::*;
    let Some((last, body)) = raw.split_last() else {
        return Err(MissingBracket);
    };
    if *last != T::from(b']') {
        return Err(MissingBracket);
    }
    if body.is_empty() {
        return Err(EmptyState);
    }
    let Some(last) = body.iter().rposition(|u| *u != T::from(b',')) else {
        return Ok(());
    };
    let mut start = 0;
    for part in body[..=last].split(|u| *u == T::from(b',')) {
        if part.is_empty() {
            return Err(EmptyState);
        }
        let key_len = part
            .iter()
            .position(|u| *u == T::from(b'='))
            .ok_or(MissingEquals)?;
        if key_len == 0 {
            return Err(EmptyKey);
        }
        if key_len + 1 == part.len() {
            return Err(EmptyValue);
        }
        let key = start..start + key_len;
        if !add(key.clone(), key.end + 1..start + part.len()) {
            return Err(Duplicate(key));
        }
        start += part.len() + 1;
    }
    Ok(())
}

/// Each property contributes three offsets (key, equals, end). This fits
/// in the input length as every nonempty pair takes at least three units.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PatternTokens", abi = "panama")]
fn states(input: &[u16], spans: &mut [i32]) -> i32 {
    if spans.len() < input.len() {
        return -7;
    }
    let mut seen = std::collections::HashSet::new();
    let mut cursor = 0;
    let result = fields(input, |k, v| {
        if !seen.insert(&input[k.clone()]) {
            return false;
        }
        spans[cursor..cursor + 3].copy_from_slice(&[k.start as i32, k.end as i32, v.end as i32]);
        cursor += 3;
        true
    });
    use StateError::*;
    match result {
        Ok(()) => cursor as i32,
        Err(MissingBracket) => -1,
        Err(EmptyState) => -2,
        Err(MissingEquals) => -3,
        Err(EmptyKey) => -4,
        Err(EmptyValue) => -5,
        Err(Duplicate(k)) => {
            spans[0] = k.start as i32;
            spans[1] = k.end as i32;
            -6
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(input: &str) -> Vec<u16> {
        input.encode_utf16().collect()
    }

    #[test]
    fn java_pattern_weights_preserve_original_spans_and_split_only_when_applicable() {
        let mut span = [0; 2];
        assert_eq!(weight(&units("10.%😺%suffix"), &mut span), 10.);
        assert_eq!(span, [4, 6]);
        assert_eq!(weight(&units("1%%x"), &mut span), 1.);
        assert_eq!(span, [2, 2]);
        assert_eq!(weight(&units("1%a\nb"), &mut span), 1.);
        assert_eq!(span, [0, 5]);
        assert_eq!(weight(&units(".5%a"), &mut span), 1.);
        assert_eq!(span, [0, 4]);
        assert!(weight(&[], &mut []).is_nan());
    }

    #[test]
    fn java_pattern_offsets_defer_number_errors_until_the_shape_is_valid() {
        let mut xyz = [0; 3];
        for (text, result) in [
            ("##test", 0),
            ("#copy@", -1),
            ("#clipBoard@[a,1,2,3]", -2),
            ("#COPY@[７,b,,]", -2),
        ] {
            assert_eq!(offset(&units(text), &mut xyz), result, "{text}");
        }
        let raw = units("#copy@[1,😺,2]");
        assert_eq!(offset(&raw, &mut xyz), -3);
        assert_eq!(&raw[xyz[0] as usize..xyz[1] as usize], &units("😺"));
        assert_eq!(offset(&units("#copy@[+１,-2,0,]"), &mut xyz), 1);
        assert_eq!(xyz, [1, -2, 0]);
        assert_eq!(offset(&raw, &mut []), -4);
    }

    #[test]
    fn java_pattern_state_validation_retains_order_equals_unicode_and_trailing_separator_rules() {
        let mut spans = [0; 32];
        for (input, result) in [
            ("x", -1),
            ("]", -2),
            ("a]", -3),
            ("=foo]", -4),
            ("a=]", -5),
            ("a=b,,x=y]", -2),
            (",,]", 0),
        ] {
            assert_eq!(states(&units(input), &mut spans), result, "{input}");
        }
        assert_eq!(states(&units("x=1,😺=b,😺=c]"), &mut spans), -6);
        assert_eq!(spans[..2], [9, 11]);
        assert_eq!(states(&units("😺=a=b,x=y,,]"), &mut spans), 6);
        assert_eq!(spans[..6], [0, 2, 6, 7, 8, 10]);
        assert_eq!(states(&units("x=1]"), &mut []), -7);
    }
}
