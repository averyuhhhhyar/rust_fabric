// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Piston's error and usage colors, kept as literal spans all the way to chat.
use crate::{Error, Expected};
use fabric::server::{
    chat::RichSpan,
    commands::{Context, Span},
};

pub(super) const AQUA: u32 = 0x55ffff;
pub(super) const GRAY: u32 = 0xaaaaaa;
pub(super) const PURPLE: u32 = 0xff55ff;
pub(super) const RED: u32 = 0xff5555;
pub(super) const GOLD: u32 = 0xffaa00;
pub(super) const YELLOW: u32 = 0xffff55;

pub(super) fn span(text: &str, color: u32) -> Span<'_> {
    Span {
        text,
        color: Some(color),
    }
}

pub(super) fn rich(text: &str, color: u32) -> RichSpan<'_> {
    RichSpan::new(text).color(color)
}

fn usage_parts<'a>(mut text: &'a str, spans: &mut Vec<Span<'a>>) {
    let mut depth = 0usize;
    while !text.is_empty() {
        let len = text.find(['<', '>', '[', ']', ' ']).unwrap_or(text.len());
        if len > 0 {
            spans.push(span(&text[..len], GOLD));
            text = &text[len..];
            continue;
        }
        let (part, rest) = text.split_at(1);
        let color = if part == " " && depth == 0 {
            RED
        } else {
            YELLOW
        };
        spans.push(span(part, color));
        match part {
            "<" | "[" => depth += 1,
            ">" | "]" => depth = depth.saturating_sub(1),
            _ => {}
        }
        text = rest;
    }
}

fn expected_parts<'a>(expected: &'a Expected, parts: &mut Vec<Span<'a>>) {
    let (words, separator, tint) = match expected {
        Expected::Text(text) => {
            parts.push(span(text, RED));
            return;
        }
        Expected::Choices(words) => (*words, span("|", YELLOW), GOLD),
        Expected::Alternatives(words) => (*words, span(", or ", RED), RED),
    };
    for (i, word) in words.iter().enumerate() {
        if i != 0 {
            parts.push(separator);
        }
        parts.push(span(word, tint));
    }
}

pub(super) fn send_error(
    source: &mut Context,
    literal: &str,
    usage: &str,
    error: Error,
) -> fabric::Result<()> {
    match error {
        Error::Game(error) => return Err(error),
        Error::User(message) => return source.reply(&message, RED),
        Error::Usage(message) => source.reply(&message, RED)?,
        Error::DuplicateFlag(name) => {
            let option = format!("[-{name} ");
            let flag = if let Some((_, tail)) = usage.split_once(&option)
                && let Some((arg, _)) = tail.split_once(']')
            {
                format!("{option}{arg}]")
            } else {
                format!("[-{name}]")
            };
            let mut parts = vec![span("Flag ", RED)];
            usage_parts(&flag, &mut parts);
            parts.push(span(" has already been specified.", RED));
            source.reply_styled(&parts)?;
        }
        Error::Missing(arg) => {
            let mut parts = vec![span("Missing argument for ", RED)];
            usage_parts(arg, &mut parts);
            parts.push(span(".", RED));
            source.reply_styled(&parts)?;
        }
        Error::Invalid {
            arg,
            reason,
            expected,
        } => {
            let mut parts = vec![span("Invalid value for ", RED)];
            usage_parts(&arg, &mut parts);
            let why = format!(" ({reason})");
            if !reason.is_empty() {
                parts.push(span(&why, RED));
            }
            parts.push(span(", acceptable values are ", RED));
            expected_parts(&expected, &mut parts);
            source.reply_styled(&parts)?;
        }
    }
    let mut parts = vec![span("Usage: ", RED), span("/", GOLD)];
    usage_parts(literal, &mut parts);
    if !usage.is_empty() {
        parts.push(span(" ", RED));
        usage_parts(usage, &mut parts);
    }
    source.reply_styled(&parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepted_enums_and_alternatives_keep_their_component_colors() {
        let mut parts = Vec::new();
        let choices = Expected::Choices(&["here", "world"]);
        expected_parts(&choices, &mut parts);
        assert_eq!(
            parts,
            [span("here", GOLD), span("|", YELLOW), span("world", GOLD)]
        );
        let mut parts = Vec::new();
        let alternatives = Expected::Alternatives(&["direction", "vector"]);
        expected_parts(&alternatives, &mut parts);
        assert_eq!(
            parts,
            [
                span("direction", RED),
                span(", or ", RED),
                span("vector", RED)
            ]
        );
    }

    #[test]
    fn usage_flag_arguments_keep_the_nested_delimiters_yellow() {
        let mut parts = Vec::new();
        usage_parts("[-be] [-m <mask>]", &mut parts);
        assert_eq!(parts[3], span(" ", RED));
        assert_eq!(parts[6], span(" ", YELLOW));
        assert_eq!(parts[8], span("mask", GOLD));
    }
}
