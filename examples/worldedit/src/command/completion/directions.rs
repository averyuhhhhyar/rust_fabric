// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Piston advances to the next argument as soon as a value converts.
//! In particular, a single compass letter already names a direction.
use super::{Context, ExtractedArg, ITEM_DIRECTIONS, Suggestions, byte_index, quote, ranged};
use crate::command::{
    arguments::{Arguments, FlagRules, direction},
    selection::PLACEMENT_TYPES,
};

use fabric::server::commands::Position;

const ORTHOGONAL: &[&str] = &[
    "back", "down", "east", "forward", "left", "me", "north", "right", "south", "up", "west",
];

pub(super) fn after(input: &str, last: &ExtractedArg, words: &[&str]) -> Suggestions {
    let (start, prefix) = if last.unclosed_quote {
        let start = byte_index(input, last.start).expect("start of quoted word");
        let mark = input[start..].chars().next().expect("opening quote");
        (start, quote(&last.text, mark).expect("valid quote"))
    } else {
        (input.len(), String::new())
    };
    Suggestions::replace(
        start,
        words.iter().map(|s| format!("{prefix} {s}")).collect(),
    )
}

fn valid_number(word: &str) -> bool {
    crate::util::numbers::integer(word).is_some()
}

pub(super) fn complete(
    source: &mut Context,
    literal: &str,
    flags: FlagRules,
    input: &str,
    preceding: &[ExtractedArg],
    last: &ExtractedArg,
) -> fabric::Result<Suggestions> {
    let empty = || Suggestions::replace(input.len(), Vec::new());
    let word = last.text.as_ref();
    let words = preceding.iter().map(|arg| arg.text.as_ref());
    if literal == "/stack" && word.starts_with('-') {
        return Ok(ranged(input, last, flags.suggest(words, word)));
    }
    let Ok(mut prior) = Arguments::parse(words, flags) else {
        return Ok(empty());
    };
    let multiple = matches!(literal, "/expand" | "/shift" | "/contract");
    let offsets = matches!(literal, "/stack" | "placement");
    let choices = if offsets { ITEM_DIRECTIONS } else { ORTHOGONAL };
    if multiple {
        match prior.next() {
            None if valid_number(word) => return Ok(after(input, last, choices)),
            None if literal == "/expand"
                && word.len() < 4
                && "vert".starts_with(&word.to_ascii_lowercase()) =>
            {
                return Ok(ranged(input, last, vec!["vert".to_owned()]));
            }
            Some(amount) if valid_number(amount) => {}
            _ => return Ok(empty()),
        }
    } else if literal == "placement" {
        let valid =
            |s: &str| PLACEMENT_TYPES.contains(&crate::internal::command::literal_key(s).as_ref());
        match prior.next() {
            None if valid(word) => return Ok(after(input, last, choices)),
            None => {
                return Ok(ranged(
                    input,
                    last,
                    super::literals(PLACEMENT_TYPES.iter().copied(), word),
                ));
            }
            Some(value) if valid(value) => {}
            _ => return Ok(empty()),
        }
    }
    if offsets || matches!(literal, "/expand" | "/contract") {
        match prior.next() {
            None if valid_number(word) => return Ok(after(input, last, choices)),
            Some(value) if !valid_number(value) => return Ok(empty()),
            _ => {}
        }
    }
    if prior.remaining() != 0 {
        return Ok(empty());
    }
    Ok(ranged(
        input,
        last,
        matching(source, word, multiple, offsets)?,
    ))
}

pub(super) fn matching(
    source: &mut Context,
    word: &str,
    multiple: bool,
    diagonals: bool,
) -> fabric::Result<Vec<String>> {
    candidates(word, multiple, diagonals, || {
        if source.player_id()?.is_some() {
            Ok(Some(source.position()?))
        } else {
            Ok(None)
        }
    })
}

fn candidates(
    word: &str,
    multiple: bool,
    diagonals: bool,
    pose: impl FnOnce() -> fabric::Result<Option<Position>>,
) -> fabric::Result<Vec<String>> {
    let start = if multiple {
        word.rfind(',').map_or(0, |i| i + 1)
    } else {
        0
    };
    let (base, tail) = word.split_at(start);
    let choices = if diagonals {
        ITEM_DIRECTIONS
    } else {
        ORTHOGONAL
    };
    let accepts = crate::internal::command::longer_prefix(tail);
    let mut matches = choices.iter().filter(|s| accepts(s)).peekable();
    if matches.peek().is_none() {
        return Ok(Vec::new());
    }
    if !tail.is_empty() {
        // Only a complete relative alias requires the live pose. Never read
        // the player a second time for repeated entries in a comma list.
        let player = if word
            .split(',')
            .any(|s| direction::relative_offset(s).is_some())
        {
            pose()?
        } else {
            None
        };
        if word
            .split(',')
            .all(|s| direction::heading(s, player, diagonals).is_ok())
        {
            return Ok(Vec::new());
        }
    }
    Ok(matches.map(|s| format!("{base}{s}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn never() -> fabric::Result<Option<Position>> {
        panic!("absolute direction requested a player pose")
    }

    #[test]
    fn direction_suffixes_use_java_case_without_replacing_previous_words() {
        assert_eq!(candidates("ſou", true, false, never).unwrap(), ["south"]);
        assert_eq!(candidates("eaſ", true, false, never).unwrap(), ["east"]);
        assert_eq!(
            candidates("EA,ſou", true, false, never).unwrap(),
            ["EA,south"]
        );
        assert!(candidates("ſouth", true, false, never).unwrap().is_empty());
    }

    #[test]
    fn consumed_names_hide_their_suffix_but_failed_lists_keep_the_prefix() {
        assert!(candidates("NE", false, true, never).unwrap().is_empty());
        assert!(candidates("N", true, false, never).unwrap().is_empty());
        assert_eq!(
            candidates("EA,RI", true, false, never).unwrap(),
            ["EA,right"]
        );
        assert_eq!(candidates("east,", true, false, never).unwrap().len(), 11);
        assert_eq!(
            candidates("bad,n", true, false, never).unwrap(),
            ["bad,north"]
        );
    }

    #[test]
    fn actor_direction_controls_acceptance_of_relative_aliases() {
        let pose = |yaw| {
            Ok(Some(Position {
                x: 0.,
                y: 0.,
                z: 0.,
                yaw,
                pitch: 0.,
                min_y: -64,
                max_y: 319,
            }))
        };
        assert!(
            candidates("M", true, false, || pose(0.))
                .unwrap()
                .is_empty()
        );
        assert_eq!(candidates("M", true, false, || pose(45.)).unwrap(), ["me"]);
        assert_eq!(candidates("M", true, false, || Ok(None)).unwrap(), ["me"]);
    }

    #[test]
    fn unfinished_numeric_quote_closes_before_the_next_argument() {
        let input = "1 '2";
        let args = crate::internal::command::parse(input, true).unwrap();
        let result = after(input, args.last().unwrap(), &["south"]);
        assert_eq!(result.start(), 2);
        assert_eq!(result.choices(), ["'2' south"]);
    }
}
