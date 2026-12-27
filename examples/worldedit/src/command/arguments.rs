// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Parse the raw argument tail using WorldEdit's optional positional and
//! single-letter flag conventions. Negative numbers remain positional.
use crate::{Error, Result, math::BlockVector3 as Point};
pub(super) mod direction;
use std::collections::VecDeque;

use fabric::server::brigadier::{FlagKind, FlagWord};

#[derive(Default)]
pub(super) struct Arguments<'a> {
    words: VecDeque<&'a str>,
    pub usage: Option<&'static str>,
    flags: u32,
    page: i32,
    options: Vec<(char, &'a str)>,
}

const fn flag_bit(c: char) -> u32 {
    if c.is_ascii_lowercase() {
        1 << (c as u32 - 'a' as u32)
    } else {
        0
    }
}

/// All flags in the pinned Fabric catalog are lowercase ASCII. Derive the
/// masks once from the same static text that generates usage diagnostics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FlagRules {
    switches: u32,
    valued: u32,
}

impl FlagRules {
    pub const fn from_usage(usage: &str) -> Self {
        let bytes = usage.as_bytes();
        let mut rules = Self {
            switches: 0,
            valued: 0,
        };
        let mut i = 0;
        while i + 2 < bytes.len() {
            if bytes[i] != b'[' || bytes[i + 1] != b'-' {
                i += 1;
                continue;
            }
            i += 2;
            let mut group = 0;
            while i < bytes.len() && bytes[i].is_ascii_lowercase() {
                group |= flag_bit(bytes[i] as char);
                i += 1;
            }
            assert!(group != 0 && i < bytes.len(), "empty flag group");
            match bytes[i] {
                b']' => rules.switches |= group,
                b' ' => {
                    assert!(group.is_power_of_two(), "only one value flag per argument");
                    rules.valued |= group;
                }
                _ => panic!("unknown flag syntax"),
            }
        }
        assert!(rules.valued & rules.switches == 0, "ambiguous flag");
        rules
    }

    pub fn kind(self, name: char) -> Option<FlagKind> {
        let bit = flag_bit(name);
        if self.switches & bit != 0 {
            Some(FlagKind::Switch)
        } else if self.valued & bit != 0 {
            Some(FlagKind::Value)
        } else {
            None
        }
    }

    /// Piston appends unmatched letters to the current prefix, including
    /// unrecognized prefixes. A flag value must not hide a later switch.
    pub fn suggest<'a>(
        self,
        prior: impl IntoIterator<Item = &'a str>,
        last: &'a str,
    ) -> Vec<String> {
        let mut unused = self.switches | self.valued;
        let mut words = prior.into_iter().chain(std::iter::once(last));
        while let Some(word) = words.next() {
            match FlagWord::parse(word, |c| self.kind(c)) {
                Ok(FlagWord::Group { switches, option }) => {
                    for name in switches.chars() {
                        unused &= !flag_bit(name);
                    }
                    if let Some(name) = option {
                        unused &= !flag_bit(name);
                        if words.next().is_none() {
                            return Vec::new();
                        }
                    }
                }
                // The suggestion provider appends unused flags to the
                // unbound prefix even when parsing would stop or fail.
                Ok(FlagWord::Positional | FlagWord::End) | Err(_) => {}
            }
        }
        ('a'..='z')
            .filter(|&name| unused & flag_bit(name) != 0)
            .map(|name| format!("{last}{name}"))
            .collect()
    }
}

type Prefix = fn(&str) -> Result<&'static str>;

type Converter<'a> = dyn FnMut(Option<char>, &str) -> Result<()> + 'a;

enum Positionals<'a> {
    Ordered {
        remaining: usize,
        convert: &'a mut Converter<'a>,
    },
    Ordinary {
        variable: usize,
    },
    Paged {
        prefix: Option<Prefix>,
    },
}

impl<'a> Arguments<'a> {
    fn record(&mut self, names: impl Iterator<Item = char>) -> Result<()> {
        for name in names {
            if self.flag(name) {
                return Err(Error::DuplicateFlag(name));
            }
            self.flags |= flag_bit(name);
        }
        Ok(())
    }

    pub fn parse(input: impl IntoIterator<Item = &'a str>, rules: FlagRules) -> Result<Self> {
        Self::parse_variable(input, rules, usize::MAX)
    }

    /// Once the first word of a variable argument has been accepted,
    /// Piston passes the entire remainder to the converter, including flags.
    pub fn parse_variable(
        input: impl IntoIterator<Item = &'a str>,
        rules: FlagRules,
        variable: usize,
    ) -> Result<Self> {
        Self::read(input, rules, Positionals::Ordinary { variable })
    }

    /// Convert the optional fixed prefix and page in input order. The first
    /// variable word consumes the rest of the line, including flag-like words.
    pub fn parse_list(
        input: impl IntoIterator<Item = &'a str>,
        rules: FlagRules,
        prefix: Option<Prefix>,
    ) -> Result<Self> {
        Self::read(input, rules, Positionals::Paged { prefix })
    }

    /// Convert in input order. A later duplicate flag or extra positional
    /// argument must not hide an earlier error from the value converter.
    pub fn parse_ordered(
        input: impl IntoIterator<Item = &'a str>,
        rules: FlagRules,
        remaining: usize,
        mut convert: impl FnMut(Option<char>, &str) -> Result<()>,
    ) -> Result<Self> {
        Self::read(
            input,
            rules,
            Positionals::Ordered {
                remaining,
                convert: &mut convert,
            },
        )
    }

    fn read(
        input: impl IntoIterator<Item = &'a str>,
        rules: FlagRules,
        mut positionals: Positionals<'_>,
    ) -> Result<Self> {
        let mut args = Self {
            page: 1,
            ..Self::default()
        };
        let mut input = input.into_iter();
        let mut flags = true;
        while let Some(word) = input.next() {
            let parsed = if flags {
                FlagWord::parse(word, |c| rules.kind(c))
            } else {
                Ok(FlagWord::Positional)
            };
            let group = match parsed {
                Ok(group) => group,
                Err(error) => {
                    // Piston checks for repeats before validating whether the
                    // current option consumes the final letter. All recognized
                    // names are single-byte ASCII, including this bad option.
                    args.record(word[1..=error.at].chars())?;
                    return Err(Error::usage(
                        "Argument-accepting flags must be at the end of combined flag groups.",
                    ));
                }
            };
            match group {
                FlagWord::End => flags = false,
                FlagWord::Positional => match &mut positionals {
                    Positionals::Ordered { remaining, convert } => {
                        if *remaining == 0 {
                            return Err(Error::usage("Too many arguments."));
                        }
                        if word.is_empty() {
                            return Err(Error::usage("Not enough arguments."));
                        }
                        *remaining -= 1;
                        convert(None, word)?;
                    }
                    Positionals::Ordinary { variable } => {
                        args.words.push_back(word);
                        if args.words.len() == *variable {
                            args.words.extend(input);
                            break;
                        }
                    }
                    Positionals::Paged { prefix } => {
                        if let Some(convert) = prefix.take() {
                            args.words.push_back(convert(word)?);
                            continue;
                        }
                        if word.is_empty() {
                            return Err(Error::usage("Not enough arguments."));
                        }
                        args.words.push_back(word);
                        for rest in input {
                            if rest.is_empty() {
                                return Err(Error::usage("Too many arguments."));
                            }
                            args.words.push_back(rest);
                        }
                        break;
                    }
                },
                FlagWord::Group { switches, option } => {
                    args.record(switches.chars().chain(option))?;
                    if let Some(name) = option {
                        let value = input
                            .next()
                            .ok_or_else(|| Error::usage("Not enough arguments."))?;
                        if let Positionals::Ordered { convert, .. } = &mut positionals {
                            if value.is_empty() {
                                return Err(Error::usage("Not enough arguments."));
                            }
                            convert(Some(name), value)?;
                        } else if name == 'p' && matches!(positionals, Positionals::Paged { .. }) {
                            if value.is_empty() {
                                return Err(Error::usage("Not enough arguments."));
                            }
                            args.page = integer(value, "[-p <page>]")?;
                        } else {
                            args.options.push((name, value));
                        }
                    }
                }
            }
        }
        Ok(args)
    }

    pub fn page(&self) -> i32 {
        self.page
    }

    pub fn flag(&self, c: char) -> bool {
        self.flags & flag_bit(c) != 0
    }
    pub fn option(&self, c: char) -> Option<&'a str> {
        self.options
            .iter()
            .find(|(key, _)| *key == c)
            .map(|(_, v)| *v)
    }
    pub fn next(&mut self) -> Option<&'a str> {
        self.words.pop_front()
    }
    pub fn remaining(&self) -> usize {
        self.words.len()
    }

    pub fn peek(&self) -> Option<&'a str> {
        self.words.front().copied()
    }
    pub fn required(&mut self, arg: &'static str) -> Result<&'a str> {
        self.next().ok_or(Error::Missing(arg))
    }
    /// Piston leaves a value that fails an optional converter for
    /// the next parameter. The final converter reports the error.
    pub fn optional_integer(&mut self, default: i32) -> i32 {
        if let Some(value) = self.peek().and_then(crate::util::numbers::integer) {
            self.next();
            value
        } else {
            default
        }
    }

    pub fn integer(&mut self, arg: &'static str, default: i32) -> Result<i32> {
        self.next().map_or(Ok(default), |s| integer(s, arg))
    }
    pub fn finish(&self) -> Result<()> {
        if self.words.is_empty() {
            Ok(())
        } else {
            Err(Error::usage("Too many arguments."))
        }
    }
}

pub fn integer(input: &str, arg: &'static str) -> Result<i32> {
    crate::util::numbers::integer(input)
        .ok_or_else(|| Error::bad_value(arg, number_error(input), "any integer"))
}

pub fn number_error(input: &str) -> String {
    format!("For input string: \"{input}\"")
}

pub fn double(input: &str, arg: &'static str, expected: &str) -> Result<f64> {
    input
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| {
            let reason = if input.is_empty() {
                "empty String".to_owned()
            } else {
                number_error(input)
            };
            Error::bad_value(arg, reason, expected)
        })
}

pub fn coordinates(raw: &str, arg: &'static str) -> Result<Point> {
    vector(raw)
        .map_err(|reason| Error::bad_value(arg, reason, "any block vector in the form x,y,z"))
}

pub fn chunk_coordinates(raw: &str) -> Result<Point> {
    let bad = |reason| {
        Error::bad_value(
            "[coordinates]",
            reason,
            "any block vector in the form x,z or x,y,z",
        )
    };
    match components(raw).map_err(bad)? {
        ([x, z, _], 2) => Ok(Point::new(x, 0, z)),
        ([x, y, z], 3) => Ok(Point::new(x, y, z)),
        _ => Err(bad("Must have [2..3] vector components".to_owned())),
    }
}

fn vector(raw: &str) -> std::result::Result<Point, String> {
    let ([x, y, z], count) = components(raw)?;
    if count != 3 {
        return Err("Must have exactly 3 vector components".to_owned());
    }
    Ok(Point::new(x, y, z))
}

fn components(raw: &str) -> std::result::Result<([i32; 3], usize), String> {
    // VectorConverter converts every component before validating arity.
    let mut parts = [0; 3];
    let mut count = 0;
    for component in raw.split(',') {
        let value =
            crate::util::numbers::integer(component).ok_or_else(|| number_error(component))?;
        if let Some(slot) = parts.get_mut(count) {
            *slot = value;
        }
        count += 1;
    }
    Ok((parts, count))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_chunk_coordinates_allow_two_components() {
        assert_eq!(chunk_coordinates("-１,+32").unwrap(), Point::new(-1, 0, 32));
        assert_eq!(chunk_coordinates("3,-8,4").unwrap(), Point::new(3, -8, 4));
        assert!(coordinates("1,2", "[coordinates]").is_err());
        for (input, expected) in [
            ("1", "Must have [2..3] vector components"),
            ("1,2,3,4", "Must have [2..3] vector components"),
            ("1,2,3,bad", "For input string: \"bad\""),
            ("1,2,", "For input string: \"\""),
        ] {
            assert!(
                matches!(chunk_coordinates(input), Err(Error::Invalid { reason, .. }) if reason == expected)
            );
        }
    }

    #[test]
    fn ordered_arguments_convert_once_before_later_errors() {
        let rules = FlagRules::from_usage("[-be] [leavePattern] [-m <mask>]");
        let mut seen = Vec::new();
        let args = Arguments::parse_ordered(["-em", "stone", "--", "-b"], rules, 1, |key, raw| {
            seen.push((key, raw.to_owned()));
            Ok(())
        })
        .unwrap();
        assert_eq!(
            seen,
            [(Some('m'), "stone".to_owned()), (None, "-b".to_owned())]
        );
        assert!(args.flag('e') && args.flag('m') && !args.flag('b'));
        let parse = |words, limit| {
            Arguments::parse_ordered(words, rules, limit, |_, value| Err(Error::message(value)))
        };
        assert!(matches!(parse(["-m","bad","-ee"],0), Err(Error::User(text)) if text=="bad"));
        assert!(matches!(parse(["bad","-m",""],1), Err(Error::User(text)) if text=="bad"));
        assert!(
            matches!(parse(["bad","-m",""],0), Err(Error::Usage(text)) if text=="Too many arguments.")
        );
        assert!(
            matches!(parse(["-m","","bad"],1), Err(Error::Usage(text)) if text=="Not enough arguments.")
        );
    }

    #[test]
    fn ordinary_variable_inputs_leave_the_tail_unconverted() {
        let flags = FlagRules::from_usage("[-a] <name> [args...]");
        let mut args = Arguments::parse_variable(["file", "value", "-a", ""], flags, 2).unwrap();
        assert!(!args.flag('a'));
        for expected in ["file", "value", "-a", ""] {
            assert_eq!(args.next(), Some(expected));
        }
        assert!(args.finish().is_ok());
    }

    #[test]
    fn text_lists_keep_late_flags_and_reject_empty_words_in_order() {
        const RULES: FlagRules = FlagRules::from_usage("[-bi] [-p <page>] <query...>");
        let parse = |words: Vec<&'static str>| Arguments::parse_list(words, RULES, None);
        let mut args = parse(vec!["-b", "-p", "3", "stone", "-p", "bad"]).unwrap();
        assert!(args.flag('b'));
        assert_eq!(args.page(), 3);
        assert_eq!(
            [args.next(), args.next(), args.next()],
            [Some("stone"), Some("-p"), Some("bad")]
        );
        for (words, expected) in [
            (vec!["", "-bb"], "Not enough arguments."),
            (vec!["-p", "", "-p", "bad"], "Not enough arguments."),
            (vec!["--", ""], "Not enough arguments."),
            (vec!["stone", "-p", ""], "Too many arguments."),
            (vec![" ", ""], "Too many arguments."),
        ] {
            let result = parse(words);
            assert!(matches!(result, Err(Error::Usage(error)) if error == expected));
        }
        for input in [
            vec!["-p", "bad", ""],
            vec!["-p", "bad", "-bb"],
            vec!["-p", "bad", "-p", "2"],
        ] {
            assert!(matches!(parse(input), Err(Error::Invalid { .. })));
        }
        assert!(matches!(
            parse(vec!["-bb", ""]),
            Err(Error::DuplicateFlag('b'))
        ));
    }

    #[test]
    fn combined_flags_and_negative_numbers_keep_piston_order() {
        let mut args = Arguments::parse(
            "stone -rh 2,4 -3 -m !air".split(' '),
            FlagRules::from_usage("[-hr] [-m <mask>] <pattern> <radii> [height]"),
        )
        .unwrap();
        assert_eq!(args.next(), Some("stone"));
        assert_eq!(args.next(), Some("2,4"));
        assert_eq!(args.integer("[height]", 1).unwrap(), -3);
        assert!(args.flag('r') && args.flag('h'));
        assert_eq!(args.option('m'), Some("!air"));
        assert!(args.finish().is_ok());
    }

    #[test]
    fn unknown_flags_are_consumed_as_positional_arguments() {
        let mut args = Arguments::parse(
            "-q stone 3".split(' '),
            FlagRules::from_usage("[-hr] <pattern> <radii>"),
        )
        .unwrap();
        assert_eq!(args.next(), Some("-q"));
        assert!(args.finish().is_err());
    }

    #[test]
    fn piston_groups_end_with_a_value_and_duplicates_are_errors() {
        const RULES: FlagRules = FlagRules::from_usage("[-be] [-m <mask>]");
        let args = Arguments::parse(["-emb", "stone"], RULES);
        assert!(matches!(args, Err(Error::Usage(_))));
        let mut args = Arguments::parse(["-bem", "white wool", "--", "-b"], RULES).unwrap();
        assert!(args.flag('b') && args.flag('e'));
        assert_eq!(args.option('m'), Some("white wool"));
        assert_eq!(args.next(), Some("-b"));
        assert!(matches!(
            Arguments::parse(["-m"], RULES),
            Err(Error::Usage(_))
        ));
        for words in [
            vec!["-ee"],
            vec!["-b", "-eb"],
            vec!["-m", "stone", "-m", "gold"],
        ] {
            assert!(matches!(
                Arguments::parse(words, RULES),
                Err(Error::DuplicateFlag(_))
            ));
        }
    }

    #[test]
    fn duplicate_flags_beat_an_invalid_value_position_only_in_known_groups() {
        const RULES: FlagRules = FlagRules::from_usage("[-be] [-m <mask>]");
        assert!(matches!(
            Arguments::parse(["-eemb"], RULES),
            Err(Error::DuplicateFlag('e'))
        ));
        assert!(matches!(
            Arguments::parse(["-m", "stone", "-mb"], RULES),
            Err(Error::DuplicateFlag('m'))
        ));
        assert!(matches!(
            Arguments::parse(["-mee"], RULES),
            Err(Error::Usage(_))
        ));
        for word in ["-eembx", "-mbx", "-eembλ"] {
            let mut args = Arguments::parse([word], RULES).unwrap();
            assert_eq!(args.next(), Some(word));
            assert!(!args.flag('e'));
        }
    }

    #[test]
    fn suggestions_append_unused_letters_and_preserve_unknown_prefixes() {
        const WAND: FlagRules = FlagRules::from_usage("[-n]");
        assert_eq!(WAND.suggest([], "-w"), ["-wn"]);
        assert_eq!(WAND.suggest([], "-"), ["-n"]);
        assert!(WAND.suggest([], "-n").is_empty());
        assert!(WAND.suggest(["-n"], "-").is_empty());
        const COPY: FlagRules = FlagRules::from_usage("[-be] [-m <mask>]");
        assert_eq!(COPY.suggest(["-m", "-b"], "-e"), ["-eb"]);
        assert_eq!(COPY.suggest(["-em", "dirt"], "-"), ["-b"]);
        assert_eq!(COPY.suggest(["--"], "-"), ["-b", "-e", "-m"]);
        assert_eq!(COPY.suggest([], "--"), ["--b", "--e", "--m"]);
        assert_eq!(COPY.suggest([], "-me"), ["-meb", "-mee", "-mem"]);
    }
}
