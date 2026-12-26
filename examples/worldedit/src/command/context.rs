// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Legacy WorldEdit CommandContext. Piston's modern lexer has stricter quote
//! handling. This interface must retain the exact source for joined strings.
use std::collections::{HashMap, HashSet};

#[derive(Debug)]
pub struct CommandContext<'a> {
    input: &'a str,
    command: &'a str,
    args: Vec<&'a str>,
    starts: Vec<usize>,
    flags: HashSet<char>,
    values: HashMap<char, &'a str>,
}

fn words(input: &str) -> Vec<(usize, &str)> {
    let mut result = Vec::new();
    let mut originals = Vec::new();
    let mut i = input.find(' ').unwrap_or(input.len());
    while i < input.len() {
        i += 1;
        let mut end = input[i..].find(' ').map_or(input.len(), |n| i + n);
        let mut value = &input[i..end];
        // CommandContext records originalArgIndices before unquoting. An
        // empty quoted argument contributes an index but no parsed value.
        if !value.is_empty() {
            originals.push(i);
        }
        if let Some(q @ ('"' | '\'')) = value.chars().next() {
            let mut at = i;
            loop {
                let stop = input[at..].find(' ').map_or(input.len(), |n| at + n);
                let tail = &input[at..stop];
                if tail.len() > 1 && tail.ends_with(q) {
                    value = &input[i + 1..stop - 1];
                    end = stop;
                    break;
                }
                if stop == input.len() {
                    break;
                }
                at = stop + 1;
            }
        }
        if !value.is_empty() {
            result.push(value);
        }
        i = end;
    }
    originals.into_iter().zip(result).collect()
}

impl<'a> CommandContext<'a> {
    pub fn parse(input: &'a str, value_flags: &[char]) -> Result<Self, String> {
        let mut parsed = Self {
            input,
            command: input.split_once(' ').map_or(input, |(head, _)| head),
            args: Vec::new(),
            starts: Vec::new(),
            flags: HashSet::new(),
            values: HashMap::new(),
        };
        let mut tokens = words(input).into_iter();
        while let Some((start, word)) = tokens.next() {
            // Match the original flag grammar exactly. Negative numbers,
            // single '-' and '--' are each positional arguments.
            let Some(group) = word.strip_prefix('-').filter(|tail| {
                !tail.is_empty() && tail.bytes().all(|c| c.is_ascii_alphabetic() || c == b'?')
            }) else {
                parsed.args.push(word);
                parsed.starts.push(start);
                continue;
            };
            for flag in group.chars() {
                if value_flags.contains(&flag) {
                    if parsed.values.contains_key(&flag) {
                        return Err(format!("Value flag '{flag}' already given"));
                    }
                    let (_, value) = tokens
                        .next()
                        .ok_or_else(|| format!("No value specified for the '-{flag}' flag."))?;
                    parsed.values.insert(flag, value);
                } else {
                    parsed.flags.insert(flag);
                }
            }
        }
        Ok(parsed)
    }

    pub fn command(&self) -> &'a str {
        self.command
    }

    pub fn has_flag(&self, flag: char) -> bool {
        self.flags.contains(&flag) || self.values.contains_key(&flag)
    }

    pub fn flag(&self, flag: char) -> Option<&'a str> {
        self.values.get(&flag).copied()
    }

    pub fn args(&self) -> &[&'a str] {
        &self.args
    }

    pub fn joined_strings(&self, index: usize) -> Option<&'a str> {
        self.starts.get(index).map(|start| &self.input[*start..])
    }

    /// Raw arguments, including the command itself and empty fields.
    pub fn slice(&self, index: usize) -> Vec<&'a str> {
        self.input.split(' ').skip(index).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoted_empty_fields_still_shift_the_legacy_joined_index() {
        let cmd = CommandContext::parse("r '' alpha  beta", &[]).unwrap();
        assert_eq!(cmd.args(), ["alpha", "beta"]);
        assert_eq!(cmd.joined_strings(0), Some("'' alpha  beta"));
        assert_eq!(cmd.joined_strings(1), Some("alpha  beta"));
    }

    #[test]
    fn combined_flags_consume_distinct_values_and_keep_original_spacing() {
        let cmd = CommandContext::parse(
            "test -opw testers \"mani world\" 'another thing'  because something",
            &['o', 'w'],
        )
        .unwrap();
        assert_eq!(cmd.command(), "test");
        assert_eq!(cmd.flag('o'), Some("testers"));
        assert_eq!(cmd.flag('w'), Some("mani world"));
        assert!(cmd.has_flag('p'));
        assert_eq!(cmd.args(), ["another thing", "because", "something"]);
        assert_eq!(
            cmd.joined_strings(0),
            Some("'another thing'  because something")
        );
        assert_eq!(cmd.joined_strings(1), Some("because something"));
    }

    #[test]
    fn unmatched_quotes_and_empty_fields_follow_legacy_behavior() {
        let command = CommandContext::parse("r \"a b -f  -2 -- ''", &[]).unwrap();
        assert_eq!(command.args(), ["\"a", "b", "-2", "--"]);
        assert!(command.has_flag('f'));
        assert_eq!(
            command.slice(0),
            ["r", "\"a", "b", "-f", "", "-2", "--", "''"]
        );
        assert!(CommandContext::parse("r -a", &['a']).is_err());
        assert!(CommandContext::parse("r -a x -a y", &['a']).is_err());
    }
}
