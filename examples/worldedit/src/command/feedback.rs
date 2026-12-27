// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Piston's error and usage colors, kept as literal spans all the way to chat.
use crate::{Error, Expected};
use fabric::server::{
    chat::RichSpan,
    commands::{Context, Span},
};
use std::panic::Location;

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

pub(super) fn usage_parts<'a>(mut text: &'a str, spans: &mut Vec<Span<'a>>) {
    let mut depth = 0usize;
    while !text.is_empty() {
        let len = text
            .find(['<', '>', '[', ']', '|', ' '])
            .unwrap_or(text.len());
        if len > 0 {
            let word = &text[..len];
            if depth != 0
                && let Some(name) = word.strip_suffix("...")
            {
                spans.push(span(name, GOLD));
                spans.push(span("...", YELLOW));
            } else {
                spans.push(span(word, GOLD));
            }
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
        Expected::CommaSeparated(value) => {
            parts.push(span("comma separated values of: ", RED));
            parts.push(span(value, RED));
            return;
        }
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

#[track_caller]
pub(super) fn illegal_argument(source: &mut Context, detail: &str) -> crate::Result<()> {
    exception(source, "IllegalArgumentException", detail)
}

#[track_caller]
pub(super) fn exception(source: &mut Context, kind: &str, detail: &str) -> crate::Result<()> {
    Ok(report_exception(source, kind, detail, Location::caller())?)
}

/// Only expose the Rust source name. A build path can contain private directories.
fn origin(site: &Location<'_>) -> String {
    let file = site.file().rsplit(['/', '\\']).next().unwrap_or_default();
    format!(
        "WorldEdit (Rust) at {file}:{}:{}",
        site.line(),
        site.column()
    )
}

fn report_exception(
    source: &mut Context,
    kind: &str,
    detail: &str,
    site: &Location<'_>,
) -> fabric::Result<()> {
    let diagnostic = format!("java.lang.{kind}: {detail}");
    let hover = origin(site);
    eprintln!("WorldEdit: {diagnostic}\n{hover}");
    source.reply("Please report this error: [See console]", RED)?;
    source.reply_rich(&[RichSpan::new(&diagnostic).hover(&hover, None)])
}

pub(super) fn send_error(
    source: &mut Context,
    literal: &str,
    usage: &str,
    error: Error,
) -> fabric::Result<()> {
    match error {
        Error::Game(error) => return Err(error),
        Error::Diagnostic(kind, detail, site) => {
            return report_exception(source, kind, &detail, site);
        }
        Error::NumberExpected(input) => {
            return source.reply_styled(&[
                span("Number expected; string \"", RED),
                span(&input, RED),
                span("\" given.", RED),
            ]);
        }
        Error::BrushRadius(maximum) => {
            return source.reply_styled(&[
                span("Maximum brush radius (in configuration): ", RED),
                span(&maximum.to_string(), RED),
            ]);
        }
        Error::ChangeLimit(limit) => {
            if literal == "brush" {
                return source.reply("Max blocks change limit reached.", RED);
            }
            return source.reply_styled(&[
                span("Max blocks changed in an operation reached (", RED),
                span(&limit.to_string(), RED),
                span(").", RED),
            ]);
        }
        Error::User(message) => return source.reply(&message, RED),
        Error::Usage(message) => source.reply(&message, RED)?,
        Error::InvalidFilename(name) => {
            return source.reply_styled(&[
                span("Filename '", RED),
                span(&name, RED),
                span("' invalid: ", RED),
                span("Invalid characters or extension missing", RED),
            ]);
        }
        Error::InvalidSubcommand(name) => {
            let mut parts = vec![span("Invalid sub-command '", RED)];
            if !name.is_empty() {
                parts.push(span(&name, GOLD));
            }
            parts.push(span("'. Options: ", RED));
            for (index, option) in usage.trim_matches(['<', '>']).split('|').enumerate() {
                if index != 0 {
                    parts.push(span(", ", RED));
                }
                parts.push(span(option, GOLD));
            }
            source.reply_styled(&parts)?;
        }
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
    fn diagnostic_hover_identifies_only_the_rust_source() {
        let marker = Location::caller();
        assert_eq!(
            origin(marker),
            format!(
                "WorldEdit (Rust) at feedback.rs:{}:{}",
                marker.line(),
                marker.column()
            )
        );
    }

    #[test]
    fn variable_arguments_and_subcommands_separate_wrapping_punctuation() {
        let mut parts = Vec::new();
        usage_parts("<load|list> [input...]", &mut parts);
        assert_eq!(
            parts,
            [
                span("<", YELLOW),
                span("load", GOLD),
                span("|", YELLOW),
                span("list", GOLD),
                span(">", YELLOW),
                span(" ", RED),
                span("[", YELLOW),
                span("input", GOLD),
                span("...", YELLOW),
                span("]", YELLOW),
            ]
        );
    }

    #[test]
    fn accepted_enums_and_alternatives_keep_their_component_colors() {
        let mut parts = Vec::new();
        let list = Expected::CommaSeparated("direction");
        expected_parts(&list, &mut parts);
        assert_eq!(
            parts,
            [
                span("comma separated values of: ", RED),
                span("direction", RED)
            ]
        );
        parts.clear();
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
