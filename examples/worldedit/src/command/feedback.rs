// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! RustEdit command feedback, usage, and diagnostic spans.
use crate::{Error, Expected};
use fabric::server::{
    chat::RichSpan,
    commands::{Context, Span},
};
use std::panic::Location;

// Use semantic roles for command-owned spans. User-provided components,
// hover contents and third-party Actor messages retain their own colors.
pub(super) const PRIMARY: u32 = 0xff5555;
pub(super) const ACCENT: u32 = 0xff8080;
pub(super) const SOFT: u32 = 0xffb3b3;
pub(super) const LINK: u32 = SOFT;
pub(super) const GRAY: u32 = 0xaaaaaa;
pub(super) const ERROR: u32 = 0xaa0000;
pub(super) const WARNING: u32 = 0xffaa00;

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
                spans.push(span(name, ACCENT));
                spans.push(span("...", SOFT));
            } else {
                spans.push(span(word, ACCENT));
            }
            text = &text[len..];
            continue;
        }
        let (part, rest) = text.split_at(1);
        let color = if part == " " && depth == 0 {
            ERROR
        } else {
            SOFT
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
            parts.push(span("comma separated values of: ", ERROR));
            parts.push(span(value, ERROR));
            return;
        }
        Expected::Text(text) => {
            parts.push(span(text, ERROR));
            return;
        }
        Expected::Choices(words) => (*words, span("|", SOFT), ACCENT),
        Expected::Alternatives(words) => (*words, span(", or ", ERROR), ERROR),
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
    format!("RustEdit at {file}:{}:{}", site.line(), site.column())
}

fn report_exception(
    source: &mut Context,
    kind: &str,
    detail: &str,
    site: &Location<'_>,
) -> fabric::Result<()> {
    let diagnostic = format!("java.lang.{kind}: {detail}");
    let hover = origin(site);
    eprintln!("RustEdit: {diagnostic}\n{hover}");
    source.reply("Please report this error: [See console]", ERROR)?;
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
                span("Number expected; string \"", ERROR),
                span(&input, ERROR),
                span("\" given.", ERROR),
            ]);
        }
        Error::BrushRadius(maximum) => {
            return source.reply_styled(&[
                span("Maximum brush radius (in configuration): ", ERROR),
                span(&maximum.to_string(), ERROR),
            ]);
        }
        Error::ChangeLimit(limit) => {
            if literal == "brush" {
                return source.reply("Max blocks change limit reached.", ERROR);
            }
            return source.reply_styled(&[
                span("Max blocks changed in an operation reached (", ERROR),
                span(&limit.to_string(), ERROR),
                span(").", ERROR),
            ]);
        }
        Error::User(message) => return source.reply(&message, ERROR),
        Error::Usage(message) => source.reply(&message, ERROR)?,
        Error::InvalidFilename(name) => {
            return source.reply_styled(&[
                span("Filename '", ERROR),
                span(&name, ERROR),
                span("' invalid: ", ERROR),
                span("Invalid characters or extension missing", ERROR),
            ]);
        }
        Error::InvalidSubcommand(name) => {
            let mut parts = vec![span("Invalid sub-command '", ERROR)];
            if !name.is_empty() {
                parts.push(span(&name, ACCENT));
            }
            parts.push(span("'. Options: ", ERROR));
            for (index, option) in usage.trim_matches(['<', '>']).split('|').enumerate() {
                if index != 0 {
                    parts.push(span(", ", ERROR));
                }
                parts.push(span(option, ACCENT));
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
            let mut parts = vec![span("Flag ", ERROR)];
            usage_parts(&flag, &mut parts);
            parts.push(span(" has already been specified.", ERROR));
            source.reply_styled(&parts)?;
        }
        Error::Missing(arg) => {
            let mut parts = vec![span("Missing argument for ", ERROR)];
            usage_parts(arg, &mut parts);
            parts.push(span(".", ERROR));
            source.reply_styled(&parts)?;
        }
        Error::Invalid {
            arg,
            reason,
            expected,
        } => {
            let mut parts = vec![span("Invalid value for ", ERROR)];
            usage_parts(&arg, &mut parts);
            let why = format!(" ({reason})");
            if !reason.is_empty() {
                parts.push(span(&why, ERROR));
            }
            parts.push(span(", acceptable values are ", ERROR));
            expected_parts(&expected, &mut parts);
            source.reply_styled(&parts)?;
        }
    }
    let mut parts = vec![span("Usage: ", ERROR), span("/", ACCENT)];
    usage_parts(literal, &mut parts);
    if !usage.is_empty() {
        parts.push(span(" ", ERROR));
        usage_parts(usage, &mut parts);
    }
    source.reply_styled(&parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_feedback_and_failures_have_distinct_styles() {
        assert_eq!(span("ok", PRIMARY).color, Some(0xff5555));
        assert_eq!(span("error", ERROR).color, Some(0xaa0000));
        assert_eq!(
            rich("warning", WARNING).bold(),
            RichSpan::new("warning").color(0xffaa00).bold()
        );
    }

    #[test]
    fn diagnostic_hover_identifies_only_the_rust_source() {
        let marker = Location::caller();
        assert_eq!(
            origin(marker),
            format!(
                "RustEdit at feedback.rs:{}:{}",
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
                span("<", SOFT),
                span("load", ACCENT),
                span("|", SOFT),
                span("list", ACCENT),
                span(">", SOFT),
                span(" ", ERROR),
                span("[", SOFT),
                span("input", ACCENT),
                span("...", SOFT),
                span("]", SOFT),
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
                span("comma separated values of: ", ERROR),
                span("direction", ERROR)
            ]
        );
        parts.clear();
        let choices = Expected::Choices(&["here", "world"]);
        expected_parts(&choices, &mut parts);
        assert_eq!(
            parts,
            [span("here", ACCENT), span("|", SOFT), span("world", ACCENT)]
        );
        let mut parts = Vec::new();
        let alternatives = Expected::Alternatives(&["direction", "vector"]);
        expected_parts(&alternatives, &mut parts);
        assert_eq!(
            parts,
            [
                span("direction", ERROR),
                span(", or ", ERROR),
                span("vector", ERROR)
            ]
        );
    }

    #[test]
    fn usage_flag_arguments_keep_the_nested_delimiters_yellow() {
        let mut parts = Vec::new();
        usage_parts("[-be] [-m <mask>]", &mut parts);
        assert_eq!(parts[3], span(" ", ERROR));
        assert_eq!(parts[6], span(" ", SOFT));
        assert_eq!(parts[8], span("mask", ACCENT));
    }
}
