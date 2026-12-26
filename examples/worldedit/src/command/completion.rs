// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit suggestions replace complete parsed arguments. Quotes, UTF-16
//! offsets and nested block properties must survive the Brigadier round trip.
use super::{Context, Handler, Spec, lookup, schematic};
use crate::{
    function::mask,
    internal::command::{ExtractedArg, escape, parse, quote},
    util::string::byte_index,
};
use fabric::server::brigadier::Suggestions;

pub(super) fn complete(
    source: &mut Context,
    literal: &str,
    input: &str,
) -> fabric::Result<Suggestions> {
    let empty = || Suggestions::replace(input.len(), Vec::new());
    let (Some(mut spec), Ok(tokens)) = (lookup(literal), parse(input, true)) else {
        return Ok(empty());
    };
    let Some((last, mut preceding)) = tokens.split_last() else {
        return Ok(empty());
    };
    while let Handler::Group(children) = spec.handler {
        let Some((child, rest)) = preceding.split_first() else {
            let mut names = Vec::new();
            for command in children {
                if command.permitted(source)? {
                    names.extend(starting_with(command.literals, last.text.as_ref()));
                }
            }
            return Ok(ranged(input, last, names));
        };
        let Some(next) = children
            .iter()
            .find(|s| s.literals.contains(&child.text.as_ref()))
        else {
            return Ok(empty());
        };
        if !next.permitted(source)? {
            return Ok(empty());
        }
        spec = next;
        preceding = rest;
    }
    if preceding.iter().any(|word| word.text.is_empty()) {
        return Ok(empty());
    }
    if spec.literals[0] == "load"
        && preceding.is_empty()
        && !last.unclosed_quote
        && !last.text.is_empty()
        && schematic::present(source, &last.text)
    {
        let formats = schematic::suggest_format("")
            .into_iter()
            .map(|name| format!(" {name}"))
            .collect();
        return Ok(Suggestions::replace(input.len(), formats));
    }
    if spec.literals[0] == "/pos" && last.text == "-s" {
        let names = super::selection::positions::CHOICES
            .iter()
            .map(|name| format!(" {name}"))
            .collect();
        return Ok(Suggestions::replace(input.len(), names));
    }
    let choices = choices(source, spec, preceding, last.text.as_ref())?;
    Ok(ranged(input, last, choices))
}

fn ranged(input: &str, last: &ExtractedArg, mut choices: Vec<String>) -> Suggestions {
    let start = byte_index(input, last.start).expect("token starts on a Unicode boundary");
    let first = input[start..].chars().next();
    for word in &mut choices {
        if let Some(mark @ ('"' | '\'')) = first {
            *word = quote(word, mark).expect("valid quote");
        } else if let std::borrow::Cow::Owned(encoded) = escape(word) {
            *word = encoded;
        }
    }
    Suggestions::replace(start, choices)
}

fn starting_with(words: &[&str], prefix: &str) -> Vec<String> {
    words
        .iter()
        .filter(|s| s.starts_with(prefix))
        .map(|s| s.to_string())
        .collect()
}

fn choices(
    source: &mut Context,
    spec: &Spec,
    preceding: &[ExtractedArg],
    last: &str,
) -> fabric::Result<Vec<String>> {
    if spec.literals[0] == "/world" && preceding.is_empty() {
        return super::world::suggestions(source, last);
    }
    let prefix = last.to_lowercase();
    if last.starts_with('-') {
        return Ok(spec
            .flags
            .suggest(preceding.iter().map(|word| word.text.as_ref()), last));
    }
    Ok(match spec.literals[0] {
        "save" | "load"
            if spec.usage.contains("[format]")
                && preceding.iter().any(|word| word.text != "-f") =>
        {
            schematic::suggest_format(&prefix)
        }
        "load" | "delete" if spec.usage.contains("<schematic>") => {
            schematic::suggest(source, &prefix)
        }
        "placement" if preceding.is_empty() => {
            starting_with(super::selection::PLACEMENT_TYPES, &prefix)
        }
        "/pos" if preceding.last().is_some_and(|arg| arg.text == "-s") => {
            starting_with(super::selection::positions::CHOICES, &prefix)
        }
        "/sel" => {
            let mut choices = starting_with(super::selection::positions::CHOICES, &prefix);
            if "list".starts_with(&prefix) {
                choices.push("list".to_owned());
            }
            choices
        }
        "/expand" | "/contract" | "/shift" if !preceding.is_empty() => starting_with(
            &[
                "north", "east", "south", "west", "up", "down", "me", "left", "right", "back",
                "forward",
            ],
            &prefix,
        ),
        _ if spec.usage.contains("pattern")
            || spec.usage.contains("mask")
            || spec.usage.contains("<to>") =>
        {
            let blocks = source.blocks()?;
            mask::suggestions(last, |part| {
                let block = part.trim_start_matches('!');
                let negation = &part[..part.len() - block.len()];
                let block = block.to_lowercase();
                let qualified = block.contains(':');
                let mut names = Vec::new();
                for key in blocks.keys() {
                    let name = if qualified {
                        key
                    } else {
                        key.strip_prefix("minecraft:").unwrap_or(key)
                    };
                    if name.starts_with(&block) {
                        names.push(format!("{negation}{name}"));
                    }
                }
                names
            })
        }
        _ => Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completion_replaces_one_whole_argument_and_restores_the_original_quote() {
        for (input, replacement) in [
            ("🪓 'my sc", "'my schematic'"),
            ("🪓 \"my sc", "\"my schematic\""),
            ("🪓 my", "\"my schematic\""),
        ] {
            let tokens = parse(input, true).unwrap();
            let result = ranged(
                input,
                tokens.last().unwrap(),
                vec!["my schematic".to_owned()],
            );
            assert_eq!(result.start(), "🪓 ".len());
            assert_eq!(result.choices(), [replacement]);
        }
    }
}
