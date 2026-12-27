// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! RandomPatternParser interprets a decimal weight only in a list. Completion
//! also accepts a first, unfinished weight. These are the prefix grammar and
//! the per-list thresholds of RandomPattern.applyBlock.
use super::{Error, Pattern, Result};

fn split(token: &str) -> Option<(&str, &str)> {
    let (digits, rest) = token.split_once('%')?;
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    (!whole.is_empty()
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit()))
    .then_some((digits, rest))
}

fn multiline(token: &str) -> bool {
    token.contains(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
}

/// The Java factory asks itself to complete the remainder after each '%'.
/// Consume a run of prefixes iteratively to avoid deeply nested requests.
pub(crate) fn unweighted(mut token: &str) -> &str {
    if !multiline(token) {
        while let Some((_, rest)) = split(token) {
            token = rest;
        }
    }
    token
}

pub(super) fn component<'a>(list: &str, token: &'a str, arg: &str) -> Result<(f64, &'a str)> {
    let Some((digits, remainder)) = split(token).filter(|_| !multiline(token)) else {
        return Ok((1., token));
    };
    // Java's split("%", 0) keeps only the second field here. In contrast
    // the completion provider uses split("%", 2) above.
    let inner = remainder.split_once('%').map_or(remainder, |p| p.0);
    if inner.is_empty() {
        return Err(Error::bad_value(
            arg,
            format!("Missing the type after the % symbol for '{list}'"),
            "any pattern",
        ));
    }
    Ok((digits.parse().expect("unsigned decimal weight"), inner))
}

pub(super) fn normalize(choices: &mut [(f64, Pattern)], total: f64) {
    // Match (offset + chance) / max. Precompute once, including NaN if
    // the sum is zero, so no actual writes receive a fabricated fallback.
    for (threshold, _) in choices {
        *threshold /= total
    }
}

impl Pattern {
    pub(crate) fn choose(choices: &mut [(f64, Self)], unit: f64) -> Result<&mut Self> {
        let index = choices.partition_point(|(cutoff, _)| *cutoff < unit);
        match choices.get_mut(index) {
            Some((cutoff, pattern)) if unit <= *cutoff => Ok(pattern),
            // The reference accepts zero weights, but an all-zero list
            // fails at the first sample, not at binding or parse time.
            _ => Err(Error::diagnostic(
                "RuntimeException",
                "ProportionalFillPattern".into(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabric::server::blocks::StateId;
    #[test]
    fn decimal_prefix_and_second_field_match_java() {
        for (token, expected) in [
            ("0%stone", (0., "stone")),
            ("101.%stone", (101., "stone")),
            ("02.5%stone", (2.5, "stone")),
            ("2%stone%ignored", (2., "stone")),
            ("2%stone%", (2., "stone")),
        ] {
            assert_eq!(component(token, token, "p").unwrap(), expected);
        }
        for raw in [
            "+1%a",
            "-1%a",
            ".5%b",
            "１%stone",
            "1.2.3%a",
            "2e0%b",
            "%a",
            "a%",
            "1%a\nb",
            "chest{Name:'a%'}",
        ] {
            assert_eq!(component(raw, raw, "p").unwrap(), (1., raw));
            assert_eq!(unweighted(raw), raw);
        }
        assert_eq!(unweighted("10%20.%sto"), "sto");
        assert_eq!(unweighted("1%%sto"), "%sto");
        for raw in ["1%", "1%%a", "1%%%"] {
            let Err(Error::Invalid { reason, .. }) = component("a,1%", raw, "p") else {
                panic!("missing diagnostic")
            };
            assert_eq!(reason, "Missing the type after the % symbol for 'a,1%'");
        }
    }

    #[test]
    fn cumulative_bin_edges_are_inclusive_even_for_zero_weight() {
        fn bucket(id: i32) -> Pattern {
            Pattern::Block(StateId::from_raw(id).unwrap())
        }
        let mut choices = [
            (0., bucket(1)),
            (1., bucket(2)),
            (1., bucket(3)),
            (3., bucket(4)),
        ];
        normalize(&mut choices, 3.);
        for (unit, expected) in [
            (0., 1),
            (f64::EPSILON, 2),
            (1. / 3., 2),
            ((1f64 / 3.).next_up(), 4),
            (1., 4),
        ] {
            let Pattern::Block(block) = Pattern::choose(&mut choices, unit).unwrap() else {
                panic!("unexpected pattern")
            };
            assert_eq!(block.raw(), expected);
        }
        let mut zeros = [(0., bucket(1)), (0., bucket(2))];
        normalize(&mut zeros, 0.);
        assert!(
            matches!(Pattern::choose(&mut zeros, 0.), Err(Error::Diagnostic("RuntimeException", detail, site))
                if detail == "ProportionalFillPattern" && site.file() == file!())
        );
    }
}
