// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit suggestions replace complete parsed arguments. Quotes, UTF-16
//! offsets and nested block properties must survive the Brigadier round trip.
mod blocks;
use super::{Context, Handler, Spec, lookup, schematic};
use crate::{
    internal::command::{ExtractedArg, escape, parse, quote},
    util::string::byte_index,
};
use fabric::server::{biomes::Biome, brigadier::Suggestions};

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
    if spec.literals[0] == "load" && !preceding.is_empty() {
        let [name] = preceding else {
            return Ok(empty());
        };
        if !schematic::present(source, &name.text) {
            return Ok(empty());
        }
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
    if matches!(spec.literals[0], "/setbiome" | "/replacebiome") {
        return biome_choices(source, spec.literals[0] == "/replacebiome", preceding, last);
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
            blocks::suggest(source, last)?
        }
        _ => Vec::new(),
    })
}

fn biome_choices(
    source: &mut Context,
    replace: bool,
    preceding: &[ExtractedArg],
    last: &str,
) -> fabric::Result<Vec<String>> {
    let position = preceding.iter().filter(|word| word.text != "-p").count();
    if replace && position == 0 {
        if last.starts_with('$') {
            let keys = source.biomes()?;
            return Ok(biome_mask(&keys, last));
        }
        if last.contains('$') {
            return Ok(Vec::new());
        }
        return blocks::suggest(source, last);
    }
    if position != usize::from(replace) {
        return Ok(Vec::new());
    }
    let keys = source.biomes()?;
    let lower = last.to_lowercase();
    if super::biomes::lookup(&keys, &lower).is_some() {
        return Ok(Vec::new());
    }
    Ok(blocks::namespaced(keys.iter().map(Biome::key), &lower))
}

fn biome_mask(keys: &[Biome], input: &str) -> Vec<String> {
    let terms = &input[1..];
    let split = terms.rfind(',').filter(|&i| i > 0).map_or(0, |i| i + 1);
    let (prior, current) = terms.split_at(split);
    blocks::namespaced(keys.iter().map(Biome::key), &current.to_lowercase())
        .into_iter()
        .filter(|name| !prior.split(',').any(|used| used == name))
        .map(|name| format!("${prior}{name}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_masks_retain_the_named_prefix_and_exclude_previous_entries() {
        let keys = ["minecraft:desert", "minecraft:deep_dark", "custom:desert"]
            .map(|key| Biome::from_key(key).unwrap());
        assert_eq!(biome_mask(&keys, "$desert,de"), ["$desert,deep_dark"]);
        assert_eq!(biome_mask(&keys, "$minecraft:des"), ["$minecraft:desert"]);
        assert_eq!(biome_mask(&keys, "$custom:d"), ["$custom:desert"]);
        assert_eq!(
            biome_mask(&keys, "$:des"),
            ["$minecraft:desert", "$custom:desert"]
        );
    }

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
