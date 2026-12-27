// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! DefaultBlockParser and SuggestionHelper. Operate on the final block of
//! a mask, preserving earlier blocks and properties in the replacement.
use crate::function::mask;
use fabric::server::{blocks::BlockProperty, commands::Context, player::Hand};
use std::collections::BTreeSet;

fn weighted_tail(input: &str) -> &str {
    crate::function::unweighted(mask::tail(input).1)
}

pub(super) fn pattern(source: &mut Context, input: &str) -> fabric::Result<Vec<String>> {
    let token = weighted_tail(input);
    let token = token.trim_start_matches('^');
    let applied = input[..input.len() - token.len()].ends_with('^');
    if applied && token.starts_with('[') || token.starts_with('!') {
        return Ok(Vec::new());
    }
    let mut choices = if applied
        && let Some((block, props)) = token.split_once('[')
        && !token.starts_with('#')
    {
        let key = block.to_lowercase();
        let Some(available) = source.block_properties(&key)? else {
            return Ok(Vec::new());
        };
        property_choices(block, props, &available, true)
    } else if token.starts_with("##") {
        categories(source, token, true)?
    } else if let Some(block) = token.strip_prefix('*') {
        block_choices(source, block, Some(input))?
            .into_iter()
            .map(|word| format!("*{word}"))
            .collect()
    } else {
        let mut words = pattern_prefixes(token);
        if !token.starts_with('#') {
            words.extend(block_choices(source, token, Some(input))?);
        }
        words
    };
    if token.len() != input.len() {
        let prefix = &input[..input.len() - token.len()];
        for choice in &mut choices {
            choice.insert_str(0, prefix);
        }
    }
    Ok(choices)
}

/// Fetch current tags only after both prefix characters. The ordinary empty
/// argument offers the two literals without enumerating the registry.
fn categories(
    source: &mut Context,
    token: &str,
    allow_states: bool,
) -> fabric::Result<Vec<String>> {
    let raw = source
        .with_level_java(|java, level| crate::command::registry::keys(java, level, "block_tag"))?;
    Ok(category_terms(raw.lines(), token, allow_states))
}
fn category_terms<'a>(
    keys: impl Iterator<Item = &'a str> + Clone,
    token: &str,
    allow_states: bool,
) -> Vec<String> {
    let prefix = if allow_states && token.starts_with("##*") {
        "##*"
    } else {
        "##"
    };
    let part = &token[prefix.len()..];
    if keys
        .clone()
        .any(|key| key == part || key.strip_prefix("minecraft:") == Some(part))
    {
        return Vec::new();
    }
    let mut names = namespaced(keys, part);
    for name in &mut names {
        name.insert_str(0, prefix)
    }
    if allow_states && token == "##" {
        names.push("##*".to_owned());
    }
    names
}

/// PatternFactory offers parser prefixes for an empty term. The
/// clipboard coordinate template appears only after a matching prefix.
fn pattern_prefixes(input: &str) -> Vec<String> {
    if input.is_empty() {
        return ["##", "##*", "#clipboard", "*", "^"]
            .map(str::to_owned)
            .into();
    }
    if !input.starts_with('#') {
        return Vec::new();
    }
    let mut names = super::starting_with(&["##", "##*"], input);
    names.extend(clipboard(input));
    names
}

fn clipboard(input: &str) -> Vec<String> {
    let (token, offset) = input
        .split_once('@')
        .map_or((input, None), |(token, value)| (token, Some(value)));
    let lower = token.to_ascii_lowercase();
    let Some(name) = ["#clipboard", "#copy"]
        .into_iter()
        .find(|name| name.starts_with(&lower))
    else {
        return Vec::new();
    };
    match offset {
        None => vec![name.to_owned(), format!("{name}@[x,y,z]")],
        Some("") => vec![format!("{input}[x,y,z]")],
        Some(_) => Vec::new(),
    }
}

/// Piston advances only when the whole argument parsed. A lone weighted
/// term is incomplete and an invalid earlier term can leave an exact
/// block name editable. Conversely a second '%' can terminate an already
/// valid legacy ID even if the displayed suffix is still incomplete.
fn consumed(
    pattern: Option<&str>,
    exact: bool,
    validate: impl FnOnce(&str) -> fabric::Result<bool>,
) -> fabric::Result<bool> {
    let Some(input) = pattern else {
        return Ok(exact);
    };
    let (earlier, last) = mask::tail(input);
    if earlier.is_empty() {
        return Ok(exact && crate::function::unweighted(last) == last);
    }
    if exact
        || last
            .split_once('%')
            .is_some_and(|(_, rest)| rest.contains('%'))
    {
        return validate(input);
    }
    Ok(false)
}

fn valid_pattern(source: &mut Context, input: &str) -> fabric::Result<bool> {
    use crate::{
        Error,
        function::{BlockCatalog, Pattern},
        local_session,
    };
    let identity = source.player_id()?.unwrap_or_default();
    // Drop the borrow before registry and permission callbacks. The
    // holder shares its immutable clipboard volume with the session.
    let clipboard = if input.contains('#') {
        local_session::clipboard(&identity)
    } else {
        None
    };
    let check = |ctx: &mut Context| {
        let primary = if input
            .as_bytes()
            .windows(4)
            .any(|s| s.eq_ignore_ascii_case(b"pos1"))
        {
            super::assigned_primary(&identity, &ctx.dimension()?)
        } else {
            None
        };
        match Pattern::parse(
            &mut BlockCatalog::default(),
            ctx,
            clipboard.as_ref(),
            input,
            "<pattern>",
            primary,
        ) {
            Ok(_) => Ok(true),
            Err(Error::Game(error)) => Err(error),
            Err(_) => Ok(false),
        }
    };
    if let Some(level) = local_session::world(&identity) {
        return Ok(source.with_level(&level, check)?.unwrap_or(false));
    }
    check(source)
}

pub(super) fn suggest(source: &mut Context, input: &str) -> fabric::Result<Vec<String>> {
    block_choices(source, input, None)
}

fn block_choices(
    source: &mut Context,
    input: &str,
    pattern: Option<&str>,
) -> fabric::Result<Vec<String>> {
    let (previous, part) = mask::tail(input);
    let raw = part.trim_start_matches('!');
    let prefix = &input[..previous.len() + part.len() - raw.len()];
    let mut choices = if raw.starts_with("##") {
        // Block tag parsing belongs to the entire mask. A comma starts a
        // block term within that parser, never a fresh tag expression.
        if !previous.is_empty() {
            return Ok(Vec::new());
        }
        categories(source, raw, false)?
    } else if let Some((block, props)) = raw.rsplit_once('[') {
        let key = block.to_lowercase();
        let hand = match key.as_str() {
            "hand" => Some(Hand::Main),
            "offhand" => Some(Hand::Off),
            _ => None,
        };
        let key = if key == "pos1" {
            let Some(key) = super::primary_type(source)? else {
                return Ok(Vec::new());
            };
            key
        } else if let Some(hand) = hand {
            let Some(key) = source.held_item(hand)? else {
                return Ok(Vec::new());
            };
            key
        } else {
            key
        };
        let Some(available) = source.block_properties(&key)? else {
            return Ok(Vec::new());
        };
        properties(block, props, &available)
    } else {
        let lower = raw.to_lowercase();
        let registry = source.blocks()?;
        // An exact argument binds to its command part. Piston would then
        // suggest the next argument, never extensions of the current name.
        let exact = crate::function::legacy_block_input(raw).is_some()
            || registry.id(&lower).is_some()
            || !lower.contains(':') && registry.id(&format!("minecraft:{lower}")).is_some();
        if consumed(pattern, exact, |input| valid_pattern(source, input))? {
            return Ok(Vec::new());
        }
        let mut names = namespaced(registry.keys(), &lower);
        if "pos1".starts_with(&lower) {
            names.push("pos1".to_owned());
        }
        let hands = ["hand", "offhand"];
        if hands.iter().any(|s| s.starts_with(&lower)) && source.player_id()?.is_some() {
            names.extend(
                hands
                    .into_iter()
                    .filter(|s| s.starts_with(&lower))
                    .map(str::to_owned),
            );
        }
        names
    };
    if !prefix.is_empty() {
        for choice in &mut choices {
            choice.insert_str(0, prefix);
        }
    }
    Ok(choices)
}

pub(in crate::command) fn namespaced<'a>(
    keys: impl Iterator<Item = &'a str>,
    lower: &str,
) -> Vec<String> {
    if lower.is_empty() || lower == ":" {
        let keys: Vec<_> = keys.collect();
        let spaces: BTreeSet<_> = keys
            .iter()
            .filter_map(|key| key.split_once(':').map(|(space, _)| space))
            .collect();
        return if spaces.len() > 1 {
            spaces
                .into_iter()
                .map(|space| format!("{space}:"))
                .collect()
        } else {
            keys.iter()
                .filter_map(|key| key.split_once(':').map(|(_, path)| path.to_owned()))
                .collect()
        };
    }
    if let Some(term) = lower.strip_prefix(':') {
        return keys
            .filter(|key| {
                key.split_once(':')
                    .is_some_and(|(_, path)| path.starts_with(term))
            })
            .map(str::to_owned)
            .collect();
    }
    if lower.contains(':') {
        return keys
            .filter(|key| key.starts_with(lower))
            .map(str::to_owned)
            .collect();
    }
    let mut spaces = BTreeSet::new();
    let mut names = Vec::new();
    for key in keys {
        if let Some((space, path)) = key.split_once(':') {
            if space.starts_with(lower) {
                spaces.insert(space);
            }
            if space == "minecraft" && path.starts_with(lower) {
                names.push(path.to_owned());
            }
        }
    }
    names.extend(spaces.into_iter().map(|space| format!("{space}:")));
    names
}

fn properties(block: &str, props: &str, available: &[BlockProperty]) -> Vec<String> {
    property_choices(block, props, available, false)
}
fn property_choices(
    block: &str,
    props: &str,
    available: &[BlockProperty],
    applied: bool,
) -> Vec<String> {
    if props.ends_with(']') || props.to_lowercase() != props {
        return Vec::new();
    }
    let (previous, last) = props.rsplit_once(',').map_or(("", props), |(prior, tail)| {
        (&props[..prior.len() + 1], tail)
    });
    let mut seen = Vec::new();
    for part in previous.split_terminator(',') {
        let Some((name, value)) = part.split_once('=') else {
            return Vec::new();
        };
        let Some(property) = available.iter().find(|p| p.name == name) else {
            return Vec::new();
        };
        if !property.values.iter().any(|v| v == value) {
            return Vec::new();
        }
        seen.push(name);
    }
    // DefaultBlockParser appends the property name to the exact input
    // for an empty suffix. SuggestionHelper normalizes nonempty suffixes.
    let prefix = if !applied && props.is_empty() {
        format!("{block}[")
    } else {
        format!("{}[{previous}", block.to_lowercase())
    };
    let unused = |property: &&BlockProperty| !seen.contains(&property.name.as_str());
    let pair = last.split_once('=');
    if let Some((name, partial)) = pair
        && !partial.is_empty()
    {
        let Some(property) = available.iter().find(|p| p.name == name) else {
            return available
                .iter()
                .map(|p| format!("{prefix}{}", p.name))
                .collect();
        };
        let matched: Vec<_> = property
            .values
            .iter()
            .filter(|v| v.starts_with(partial))
            .collect();
        if let [value] = matched.as_slice()
            && value.as_str() == partial
        {
            let full = format!("{prefix}{name}={partial}");
            let mut out = vec![format!("{full}] ")];
            if property.values.len() > 1 {
                out.push(format!("{full},"));
            }
            return out;
        }
        return property
            .values
            .iter()
            .filter(|v| matched.is_empty() || v.starts_with(partial))
            .map(|v| format!("{prefix}{name}={v}"))
            .collect();
    }
    let name = pair.map_or(last, |(name, _)| name);
    let matched: Vec<_> = available
        .iter()
        .filter(unused)
        .filter(|p| p.name.starts_with(name))
        .collect();
    if (applied || !props.is_empty())
        && let [property] = matched.as_slice()
    {
        return property
            .values
            .iter()
            .map(|v| format!("{prefix}{}={v}", property.name))
            .collect();
    }
    available
        .iter()
        .filter(unused)
        .filter(|p| matched.is_empty() || p.name.starts_with(name))
        .map(|p| format!("{prefix}{}=", p.name))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn dynamic_tag_prefixes_distinguish_every_state_and_exact_labels() {
        let schema = [property("axis", &["x", "y", "z"])];
        assert_eq!(properties("oak_log", "", &schema), ["oak_log[axis="]);
        assert_eq!(properties("Pos1", "", &schema), ["Pos1[axis="]);
        assert_eq!(
            properties("Hand", "a", &schema),
            ["hand[axis=x", "hand[axis=y", "hand[axis=z"]
        );
        assert_eq!(
            crate::function::legacy_block_input("RED"),
            Some("minecraft:red_wool")
        );
        assert_eq!(
            property_choices("oak_log", "", &schema, true),
            ["oak_log[axis=x", "oak_log[axis=y", "oak_log[axis=z"]
        );
        let words = |input, allow| {
            super::category_terms(
                ["minecraft:oak_logs", "minecraft:planks"].into_iter(),
                input,
                allow,
            )
        };
        assert_eq!(words("##oak_", true), ["##oak_logs"]);
        assert_eq!(words("##*oak_", true), ["##*oak_logs"]);
        assert!(words("##*oak_", false).is_empty());
        assert!(words("##oak_logs", true).is_empty());
        assert_eq!(words("##minecraft:pla", true), ["##minecraft:planks"]);
    }

    use super::*;
    fn property(name: &str, values: &[&str]) -> BlockProperty {
        BlockProperty {
            name: name.into(),
            values: values.iter().map(|s| s.to_string()).collect(),
        }
    }
    #[test]
    fn clipboard_prefixes_respect_pattern_comma_and_weight_boundaries() {
        for input in ["", "dirt,", "5%", "stone,10%"] {
            let token = weighted_tail(input);
            assert_eq!(
                pattern_prefixes(token),
                ["##", "##*", "#clipboard", "*", "^"]
            );
        }
        assert_eq!(
            pattern_prefixes("#"),
            ["##", "##*", "#clipboard", "#clipboard@[x,y,z]"]
        );
        assert_eq!(pattern_prefixes("#co"), ["#copy", "#copy@[x,y,z]"]);
        assert!(pattern_prefixes("stone").is_empty());
    }

    #[test]
    fn percentages_apply_only_to_the_last_pattern_outside_brackets() {
        for input in [
            "50%stone,oa",
            "50%stone,50%oa",
            "stone,10%10%oa",
            "1.%oa",
            "stone[axis=x,type=a],1.5%oa",
        ] {
            assert_eq!(weighted_tail(input), "oa");
        }
        for input in ["!5%a", ".1%a", "2.1.3%a", "%a", "-3%a"] {
            assert_eq!(weighted_tail(input), input);
        }
    }

    #[test]
    fn exact_suffix_only_advances_when_the_whole_pattern_bound() {
        for (input, exact, advanced) in [
            ("stone", true, true),
            ("^stone", true, true),
            ("50%stone", true, false),
            ("0%stone", true, false),
            ("50%sto", false, false),
            ("10%stone,50%sto", false, false),
            ("chest{CustomName:'a,b'}", false, false),
        ] {
            assert_eq!(
                consumed(Some(input), exact, |_| unreachable!()).unwrap(),
                advanced
            );
        }
        assert!(consumed(None, true, |_| unreachable!()).unwrap());
        // Use the shared command parser for these ambiguous forms.
        for (input, exact, valid) in [
            ("50%stone,50%stone", true, true),
            ("stone,,stone", true, false),
            ("+1%stone,stone", true, false),
            ("stone,10%10%sto", false, true),
            ("stone,10%%sto", false, false),
        ] {
            let mut checked = false;
            let advanced = consumed(Some(input), exact, |whole| {
                checked = true;
                assert_eq!(whole, input);
                Ok(valid)
            })
            .unwrap();
            assert!(checked);
            assert_eq!(advanced, valid);
        }
    }

    #[test]
    fn only_one_namespace_may_be_omitted() {
        let keys = ["minecraft:stone", "other:stone", "other:stick"];
        assert_eq!(namespaced(keys.into_iter(), ""), ["minecraft:", "other:"]);
        assert_eq!(namespaced(keys.into_iter(), "st"), ["stone"]);
        assert_eq!(namespaced(keys.into_iter(), ":st"), keys);
        assert_eq!(
            namespaced(keys.into_iter(), "other:s"),
            ["other:stone", "other:stick"]
        );
        assert_eq!(namespaced(["minecraft:stone"].into_iter(), ""), ["stone"]);
    }
    #[test]
    fn property_names_values_and_continuation_use_the_valid_prefix() {
        let log = [property("axis", &["x", "y", "z"])];
        assert_eq!(properties("oak_log", "", &log), ["oak_log[axis="]);
        assert_eq!(
            properties("oak_log", "ax", &log),
            ["oak_log[axis=x", "oak_log[axis=y", "oak_log[axis=z"]
        );
        assert_eq!(
            properties("oak_log", "axis=x", &log),
            ["oak_log[axis=x] ", "oak_log[axis=x,"]
        );
        let stair = [
            property("facing", &["east", "west"]),
            property("waterlogged", &["true", "false"]),
        ];
        assert_eq!(
            properties("stairs", "facing=west,w", &stair),
            [
                "stairs[facing=west,waterlogged=true",
                "stairs[facing=west,waterlogged=false"
            ]
        );
        assert!(properties("stairs", "facing=bad,w", &stair).is_empty());
        assert!(properties("stairs", "FACING", &stair).is_empty());
    }
}
