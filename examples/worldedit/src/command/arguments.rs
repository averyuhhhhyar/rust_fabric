// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Parse the raw argument tail using WorldEdit's optional positional and
//! single-letter flag conventions. Negative numbers remain positional.
use crate::{Error, Result, math::BlockVector3 as Point};
use fabric::server::commands::Position;
use std::collections::VecDeque;

pub(super) struct Arguments<'a> {
    words: VecDeque<&'a str>,
    flags: u32,
    options: Vec<(char, &'a str)>,
}

fn flag_bit(c: char) -> u32 {
    if c.is_ascii_lowercase() {
        1 << (c as u32 - 'a' as u32)
    } else {
        0
    }
}

impl<'a> Arguments<'a> {
    pub fn parse(input: impl IntoIterator<Item = &'a str>, usage: &str) -> Self {
        let mut words = VecDeque::new();
        let mut flags = 0;
        let mut options = Vec::new();
        let mut switches = 0;
        let mut values = 0;
        for tail in usage.split("[-").skip(1) {
            let group = tail.split(']').next().unwrap_or_default();
            if let Some((c, _)) = group.split_once(' ') {
                values |= c.chars().next().map_or(0, flag_bit);
            } else {
                switches |= group.chars().fold(0, |bits, c| bits | flag_bit(c));
            }
        }
        let mut input = input.into_iter();
        while let Some(word) = input.next() {
            if word == "--" {
                words.extend(input);
                break;
            }
            if let Some(letters) = word.strip_prefix('-')
                && !letters.is_empty()
            {
                if letters.chars().all(|c| switches & flag_bit(c) != 0) {
                    flags |= letters.chars().fold(0, |bits, c| bits | flag_bit(c));
                    continue;
                }
                if letters.len() == 1
                    && let Some(c) = letters.chars().next()
                    && values & flag_bit(c) != 0
                    && let Some(value) = input.next()
                {
                    options.push((c, value));
                    continue;
                }
            }
            words.push_back(word);
        }
        Self {
            words,
            flags,
            options,
        }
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
    pub fn peek(&self) -> Option<&'a str> {
        self.words.front().copied()
    }
    pub fn required(&mut self, arg: &'static str) -> Result<&'a str> {
        self.next().ok_or(Error::Missing(arg))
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
    let bad = |reason: String| Error::bad_value(arg, reason, "any block vector in the form x,y,z");
    let parts: Vec<_> = raw.split(',').collect();
    let [x, y, z] = parts.as_slice() else {
        return Err(bad("Must have exactly 3 vector components".to_owned()));
    };
    let parse = |s: &str| crate::util::numbers::integer(s).ok_or_else(|| bad(number_error(s)));
    Ok(Point::new(parse(x)?, parse(y)?, parse(z)?))
}

pub fn direction(input: Option<&str>, pos: Position) -> Result<Point> {
    let aim = if pos.pitch < -66. {
        Point::UP
    } else if pos.pitch > 66. {
        -Point::UP
    } else {
        match ((pos.yaw / 90.).round() as i32).rem_euclid(4) {
            0 => Point::SOUTH,
            1 => -Point::EAST,
            2 => -Point::SOUTH,
            _ => Point::EAST,
        }
    };
    let heading = input.unwrap_or("me").to_ascii_lowercase();
    match heading.as_str() {
        "me" | "forward" | "f" => Ok(aim),
        "back" | "b" => Ok(-aim),
        "right" | "r" => Ok(Point::new(-aim.z, 0, aim.x)),
        "left" | "l" => Ok(Point::new(aim.z, 0, -aim.x)),
        "east" | "e" => Ok(Point::EAST),
        "west" | "w" => Ok(-Point::EAST),
        "up" | "u" => Ok(Point::UP),
        "down" | "d" => Ok(-Point::UP),
        "south" | "s" => Ok(Point::SOUTH),
        "north" | "n" => Ok(-Point::SOUTH),
        "northeast" | "ne" => Ok(Point::EAST - Point::SOUTH),
        "northwest" | "nw" => Ok(-Point::EAST - Point::SOUTH),
        "southeast" | "se" => Ok(Point::EAST + Point::SOUTH),
        "southwest" | "sw" => Ok(-Point::EAST + Point::SOUTH),
        _ => Err(Error::bad_value(
            "[direction]",
            format!("Unknown direction: {heading}"),
            "any direction",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combined_flags_and_negative_numbers_keep_piston_order() {
        let mut args = Arguments::parse(
            "stone -rh 2,4 -3 -m !air".split(' '),
            "[-hr] [-m <mask>] <pattern> <radii> [height]",
        );
        assert_eq!(args.next(), Some("stone"));
        assert_eq!(args.next(), Some("2,4"));
        assert_eq!(args.integer("[height]", 1).unwrap(), -3);
        assert!(args.flag('r') && args.flag('h'));
        assert_eq!(args.option('m'), Some("!air"));
        assert!(args.finish().is_ok());
    }

    #[test]
    fn unknown_flags_are_consumed_as_positional_arguments() {
        let mut args = Arguments::parse("-q stone 3".split(' '), "[-hr] <pattern> <radii>");
        assert_eq!(args.next(), Some("-q"));
        assert!(args.finish().is_err());
    }
}
