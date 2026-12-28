// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! WorldEdit suggestions replace complete parsed arguments. Quotes, UTF-16
//! offsets and nested block properties must survive the Brigadier round trip.
mod blocks;
mod directions;
use super::{
    Context, Handler, Spec,
    arguments::{Arguments, FlagRules},
    lookup, schematic,
};
use crate::{
    internal::command::{ExtractedArg, escape, parse, quote},
    util::string::byte_index,
};
use fabric::server::{
    biomes::Biome,
    brigadier::{FlagWord, Suggestions},
};

/// Prefixes registered by MaskFactory in addition to block and hand names.
const MASK_PREFIXES: &[&str] = &[
    "!",
    "##",
    "#air",
    "#clipboard",
    "#dregion",
    "#existing",
    "#exposed",
    "#fullcube",
    "#region",
    "#solid",
    "$",
    "%",
    "<",
    "=",
    ">",
    "^=[",
    "^[",
    "~",
];

fn mask_flag(spec: &Spec, word: &str) -> bool {
    matches!(
        FlagWord::parse(word, |c| spec.flags.kind(c)),
        Ok(FlagWord::Group {
            option: Some('m'),
            ..
        })
    ) && (spec.usage.contains("[-m <mask>]") || spec.usage.contains("[-m <sourceMask>]"))
}

/// Only inspect existing actor state. An incomplete argument must never
/// create a session, prepare an edit or evaluate a user expression.
fn selection_available(source: &mut Context) -> fabric::Result<bool> {
    use crate::local_session;
    let identity = source.player_id()?.unwrap_or_default();
    let Some(owner) = local_session::existing(&identity) else {
        return Ok(false);
    };
    let dimension = local_session::world(&identity);
    let level = match dimension.as_deref() {
        Some(world) => world.to_owned(),
        None => source.dimension()?,
    };
    Ok(owner.try_borrow().is_ok_and(|actor| {
        actor
            .assigned_selection()
            .is_some_and(|(world, selector)| world == level && selector.selection().is_ok())
    }))
}

fn biome_list(keys: &[Biome], terms: &str) -> bool {
    terms
        .split(',')
        .all(|name| super::biomes::lookup(keys, name).is_some())
}

/// Check request-dependent operands separately from state-only block
/// masks. The parser for an optional source can also suggest a complete
/// token if the required target parser has not consumed it.
fn mask_choices(source: &mut Context, input: &str, optional: bool) -> fabric::Result<Vec<String>> {
    let term = input.trim_start_matches('!');
    let mut choices = if let Some(terms) = term.strip_prefix('$') {
        let keys = source.biomes()?;
        if !optional && biome_list(&keys, &terms.to_lowercase()) {
            return Ok(Vec::new());
        }
        biome_mask(&keys, term)
    } else if term.starts_with('%') {
        if !optional && chance(term) {
            return Ok(Vec::new());
        }
        starting_with(&["%10", "%25", "%50", "%75"], term)
    } else if term.starts_with('#') && !term.starts_with("##") {
        if !optional && MASK_PREFIXES.contains(&term) && valid_mask(source, term, "<mask>")? {
            return Ok(Vec::new());
        }
        starting_with(MASK_PREFIXES, term)
    } else {
        let mut names = blocks::suggest(source, term)?;
        names.extend(starting_with(MASK_PREFIXES, term));
        names
    };
    if term.len() != input.len() {
        let negation = &input[..input.len() - term.len()];
        for suggestion in &mut choices {
            suggestion.insert_str(0, negation);
        }
    }
    Ok(choices)
}

fn chance(term: &str) -> bool {
    term.strip_prefix('%')
        .and_then(crate::util::numbers::integer)
        .is_some_and(|value| (0..=100).contains(&value))
}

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
            // SubCommandPart accepts exact aliases, but only advertises
            // primary names. Check permission before any child suggestions.
            if let Some(child) = children
                .iter()
                .find(|s| s.literals.contains(&last.text.as_ref()))
            {
                if !child.permitted(source)? {
                    return Ok(empty());
                }
                let words = choices(source, child, &[], "")?;
                return Ok(after(input, last, words));
            }
            let matches = crate::internal::command::longer_prefix(&last.text);
            let mut names = Vec::new();
            for command in children {
                let name = command.literals[0];
                if matches(name) && command.permitted(source)? {
                    names.push(name.to_owned());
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
    if spec.literals[0] == "load" {
        if let [name] = preceding {
            if !schematic::present(source, &name.text) {
                return Ok(empty());
            }
            return Ok(ranged(
                input,
                last,
                schematic::formats_for_argument(&last.text),
            ));
        }
        if !preceding.is_empty() {
            return Ok(empty());
        }
        if !last.text.is_empty() && schematic::present(source, &last.text) {
            return Ok(after(input, last, schematic::formats_for_argument("")));
        }
    }
    if spec.literals[0] == "save" {
        return Ok(save(input, preceding, last, spec.flags));
    }
    if mask_flag(spec, &last.text) {
        let mut names = mask_choices(source, "", false)?;
        for name in &mut names {
            name.insert(0, ' ');
        }
        return Ok(Suggestions::replace(input.len(), names));
    }
    if preceding
        .last()
        .is_some_and(|arg| mask_flag(spec, &arg.text))
    {
        return Ok(ranged(
            input,
            last,
            mask_choices(source, &last.text, false)?,
        ));
    }
    if spec.literals[0] == "/perf"
        && preceding.iter().all(|word| word.text == "-h")
        && super::performance::effect(&last.text).is_some()
    {
        return Ok(after(input, last, super::performance::STATES));
    }
    if spec.literals[0] == "/pos" && last.text == "-s" {
        let names = super::selection::positions::CHOICES
            .iter()
            .map(|name| format!(" {name}"))
            .collect();
        return Ok(Suggestions::replace(input.len(), names));
    }
    if matches!(spec.literals[0], "apply" | "paint")
        && preceding.last().is_some_and(|arg| arg.text == "item")
        && !last.unclosed_quote
        && !last.text.is_empty()
        && source.has_permission("worldedit:brush.item")?
        && item_exists(source, &last.text)?
    {
        return Ok(Suggestions::replace(
            input.len(),
            ITEM_DIRECTIONS
                .iter()
                .map(|name| format!(" {name}"))
                .collect(),
        ));
    }
    if matches!(
        spec.literals[0],
        "/expand" | "/contract" | "/shift" | "/stack" | "/flip" | "placement"
    ) {
        return directions::complete(source, spec.literals[0], spec.flags, input, preceding, last);
    }
    // Once the source mask binds, Brigadier inserts a space and the next
    // biome name at the cursor instead of replacing the final argument.
    if spec.literals[0] == "/replacebiome"
        && preceding.iter().all(|word| word.text == "-p")
        && !last.unclosed_quote
        && !last.text.is_empty()
        && !last.text.starts_with('-')
        && valid_mask(source, &last.text, "<from>")?
    {
        let mut names = biome_choices(source, false, &[], "")?;
        for name in &mut names {
            name.insert(0, ' ');
        }
        return Ok(Suggestions::replace(input.len(), names));
    }
    let choices = choices(source, spec, preceding, last.text.as_ref())?;
    Ok(ranged(input, last, choices))
}

const ITEM_DIRECTIONS: &[&str] = &[
    "back",
    "down",
    "east",
    "forward",
    "left",
    "me",
    "north",
    "northeast",
    "northwest",
    "right",
    "south",
    "southeast",
    "southwest",
    "up",
    "west",
];
fn item_exists(source: &mut Context, input: &str) -> fabric::Result<bool> {
    let name = crate::world::registry::convert_legacy_item(input).to_lowercase();
    let items = source.items()?;
    Ok(matches!(name.as_str(), "hand" | "offhand")
        || items.id(&name).is_some()
        || items.id(&format!("minecraft:{name}")).is_some())
}

fn after(
    input: &str,
    last: &ExtractedArg,
    words: impl IntoIterator<Item = impl std::fmt::Display>,
) -> Suggestions {
    let (start, prefix) = if last.unclosed_quote {
        let start = byte_index(input, last.start).expect("start of quoted word");
        let mark = input[start..].chars().next().expect("opening quote");
        (start, quote(&last.text, mark).expect("valid quote"))
    } else {
        (input.len(), String::new())
    };
    Suggestions::replace(
        start,
        words.into_iter().map(|s| format!("{prefix} {s}")).collect(),
    )
}

fn registry(preceding: &[ExtractedArg], last: &str, flags: FlagRules) -> Vec<String> {
    let words = preceding.iter().map(|arg| arg.text.as_ref());
    if Arguments::parse_list(words, flags, Some(super::registry::name))
        .is_ok_and(|prior| prior.remaining() == 0)
    {
        return literals(super::registry::NAMES.iter().copied(), last);
    }
    Vec::new()
}

fn save(
    input: &str,
    preceding: &[ExtractedArg],
    last: &ExtractedArg,
    flags: FlagRules,
) -> Suggestions {
    let prior = preceding.iter().map(|arg| arg.text.as_ref());
    let word = last.text.as_ref();
    let empty = || Suggestions::replace(input.len(), Vec::new());
    if word.starts_with('-') {
        let unused = flags.suggest(prior.clone(), word);
        if !unused.is_empty() && word != "-f" {
            return ranged(input, last, unused);
        }
    }
    // A bound filename or following switch starts a fresh format.
    let Ok(args) = Arguments::parse(prior.chain([word]), flags) else {
        return empty();
    };
    match args.remaining() {
        1 if !word.is_empty() => after(input, last, schematic::formats_for_argument("")),
        2 if word != "-f" || !args.flag('f') => {
            ranged(input, last, schematic::formats_for_argument(word))
        }
        _ => empty(),
    }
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
    // An unresolved mask or pattern parser can still offer the exact
    // spelling already typed. Leave ordinary Brigadier filtering intact.
    let keep = (last.text.trim_start_matches('!').starts_with(['#', '$'])
        || last.text.contains([',', '%']))
        && choices.iter().any(|word| word == &input[start..]);
    let result = Suggestions::replace(start, choices);
    if keep {
        result.including_unchanged()
    } else {
        result
    }
}

/// Piston filters literal converters against the original UTF-16 prefix.
pub(super) fn literals<'a>(names: impl IntoIterator<Item = &'a str>, input: &str) -> Vec<String> {
    let accepts = crate::internal::command::longer_prefix(input);
    names
        .into_iter()
        .filter(|s| accepts(s))
        .map(str::to_owned)
        .collect()
}

fn selectors(input: &str, allow_list: bool) -> Vec<String> {
    // Once "poly" binds, Piston advances instead of offering "polyextend".
    // Accepted aliases are not primary keys in the converter.
    if crate::regions::SelectionMode::parse(input).is_some() {
        return Vec::new();
    }
    let names = super::selection::positions::CHOICES.iter().copied();
    literals(names.chain(allow_list.then_some("list")), input)
}

fn starting_with(words: &[&str], prefix: &str) -> Vec<String> {
    words
        .iter()
        .filter(|s| s.starts_with(prefix))
        .map(|s| s.to_string())
        .collect()
}

/// Piston resolves a supplied source mask against the clipboard before
/// suggesting another flag. Plain switches need no clipboard.
fn clipboard_mask(source: &mut Context, mask: &str) -> fabric::Result<bool> {
    use crate::local_session;
    let identity = source.player_id()?.unwrap_or_default();
    if !local_session::has_clipboard(&identity) {
        return Ok(false);
    }
    valid_mask(source, mask, "<sourceMask>")
}

/// Only read a selection in its assigned dimension. Release the actor
/// borrow before any world access and never create a session to complete.
fn assigned_primary(identity: &str, level: &str) -> Option<crate::math::BlockVector3> {
    let owner = crate::local_session::existing(identity)?;
    let actor = owner.try_borrow().ok()?;
    let (assigned, selector) = actor.assigned_selection()?;
    if assigned == level {
        selector.placement_primary()
    } else {
        None
    }
}

fn primary_type(source: &mut Context) -> fabric::Result<Option<String>> {
    use crate::local_session;
    let identity = source.player_id()?.unwrap_or_default();
    let read = |source: &mut Context| -> fabric::Result<Option<String>> {
        let Some(point) = assigned_primary(&identity, &source.dimension()?) else {
            return Ok(None);
        };
        let mut raw = [-1];
        source.snapshot_points_into(&[[point.x, point.y, point.z]], &mut raw)?;
        let Some(state) = fabric::server::blocks::StateId::from_raw(raw[0]) else {
            return Ok(None);
        };
        Ok(Some(
            crate::function::split_state(&source.block_name(state)?)
                .0
                .to_owned(),
        ))
    };
    if let Some(level) = local_session::world(&identity) {
        return Ok(source.with_level(&level, read)?.flatten());
    }
    read(source)
}

fn valid_mask(source: &mut Context, mask: &str, arg: &str) -> fabric::Result<bool> {
    use crate::local_session;
    let term = mask.trim_start_matches('!');
    match term {
        "#region" | "#sel" | "#selection" => return selection_available(source),
        "#dregion" | "#dsel" | "#dselection" | "#exposed" | "#surface" => return Ok(true),
        "#clipboard" | "#copy" => {
            return Ok(local_session::has_clipboard(
                &source.player_id()?.unwrap_or_default(),
            ));
        }
        _ if term.starts_with('%') => return Ok(chance(term)),
        _ => {}
    }
    if let Some(terms) = term.strip_prefix('$') {
        return Ok(biome_list(&source.biomes()?, terms));
    }
    if let Some(tag) = term.strip_prefix("##") {
        let name = tag.to_lowercase();
        let keys = source
            .with_level_java(|java, level| super::registry::keys(java, level, "block_tag"))?;
        return Ok(keys
            .lines()
            .any(|key| key == name || key.strip_prefix("minecraft:") == Some(name.as_str())));
    }
    if mask
        .as_bytes()
        .windows(4)
        .any(|s| s.eq_ignore_ascii_case(b"pos1"))
    {
        let identity = source.player_id()?.unwrap_or_default();
        let validate = |ctx: &mut Context| -> fabric::Result<bool> {
            let primary = assigned_primary(&identity, &ctx.dimension()?);
            check_mask(ctx, mask, arg, primary)
        };
        if let Some(level) = crate::local_session::world(&identity) {
            return Ok(source.with_level(&level, validate)?.unwrap_or(false));
        }
        return validate(source);
    }
    check_mask(source, mask, arg, None)
}

fn check_mask(
    source: &mut Context,
    mask: &str,
    arg: &str,
    primary: Option<crate::math::BlockVector3>,
) -> fabric::Result<bool> {
    use crate::{
        Error,
        function::{BlockCatalog, Mask},
    };
    match Mask::parse(&mut BlockCatalog::default(), source, mask, arg, primary) {
        Ok(_) => Ok(true),
        Err(Error::Game(error)) => Err(error),
        Err(_) => Ok(false),
    }
}

/// Only the first -- ends flag parsing. Subsequent occurrences are values.
/// A second pattern is available to //replace after a valid source mask.
fn accepts_pattern<'a>(
    replace: bool,
    prior: impl Iterator<Item = &'a str>,
    valid: impl FnOnce(&str) -> fabric::Result<bool>,
) -> fabric::Result<bool> {
    let mut ended = false;
    let mut words = prior.filter(|&word| {
        let marker = !ended && word == "--";
        ended |= marker;
        !marker
    });
    match words.next() {
        None => Ok(true),
        Some(mask) if replace && !mask.is_empty() && words.next().is_none() => valid(mask),
        Some(_) => Ok(false),
    }
}

// An unknown switch is consumed as a positional argument by Piston.
// It invalidates suggestions even after a valid shape and brush radius.
fn shape_position<'a>(spec: &Spec, prior: impl Iterator<Item = &'a str>) -> Option<usize> {
    let mut n = 0;
    for word in prior {
        if word
            .strip_prefix('-')
            .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()))
        {
            if !matches!(
                FlagWord::parse(word, |c| spec.flags.kind(c)),
                Ok(FlagWord::Group { option: None, .. })
            ) {
                return None;
            }
        } else {
            n += 1;
        }
    }
    Some(n)
}

fn choices(
    source: &mut Context,
    spec: &Spec,
    preceding: &[ExtractedArg],
    last: &str,
) -> fabric::Result<Vec<String>> {
    if spec.usage.contains("<shape>") {
        let Some(position) = shape_position(spec, preceding.iter().map(|word| word.text.as_ref()))
        else {
            return Ok(Vec::new());
        };
        if last.starts_with('-') {
            return Ok(spec
                .flags
                .suggest(preceding.iter().map(|word| word.text.as_ref()), last));
        }
        if position == 0 {
            return Ok(literals(super::tool::brush::SHAPES.iter().copied(), last));
        }
        if matches!(spec.literals[0], "snow" | "deform" | "raise" | "lower") {
            return Ok(Vec::new());
        }
        if spec.literals[0] == "biome" {
            return biome_choices(source, false, &[], last);
        }
        if matches!(spec.literals[0], "paint" | "apply")
            && let Some(index) = preceding.iter().position(|arg| arg.text == "item")
        {
            if !source.has_permission("worldedit:brush.item")? {
                return Ok(Vec::new());
            }
            let items = source.items()?;
            return Ok(match &preceding[index + 1..] {
                [] => blocks::namespaced(items.keys(), &last.to_lowercase()),
                [item] if item_exists(source, &item.text)? => {
                    directions::matching(source, last, false, true)?
                }
                _ => Vec::new(),
            });
        }
        if matches!(spec.literals[0], "forest" | "feature")
            || preceding.iter().any(|arg| arg.text == "forest")
        {
            let keys = if spec.literals[0] == "feature" {
                super::feature::Kind::Feature.keys(source)?
            } else {
                super::layers::forest::tree_keys(source)?
            };
            let lower = last.to_lowercase();
            if super::feature::lookup(&keys, &lower).is_some() {
                return Ok(Vec::new());
            }
            return Ok(blocks::namespaced(keys.lines(), &lower));
        }
        if matches!(spec.literals[0], "paint" | "apply")
            && !preceding.iter().any(|arg| arg.text == "set")
        {
            let options: &[&str] = if source.has_permission("worldedit:brush.item")? {
                &["set", "forest", "item"]
            } else {
                &["set", "forest"]
            };
            return Ok(starting_with(options, last));
        }
        return blocks::pattern(source, last);
    }
    if preceding.is_empty()
        && let Some(kind) = super::feature::Kind::command(spec.literals[0])
    {
        let keys = kind.keys(source)?;
        let lower = last.to_lowercase();
        if super::feature::lookup(&keys, &lower).is_some() {
            return Ok(Vec::new());
        }
        return Ok(blocks::namespaced(keys.lines(), &lower));
    }
    if (matches!(spec.literals[0], "/forest" | "tree") && preceding.is_empty())
        || (spec.literals[0] == "forestgen" && preceding.len() == 1)
    {
        let keys = super::layers::forest::tree_keys(source)?;
        let lower = last.to_lowercase();
        if super::feature::lookup(&keys, &lower).is_some() {
            return Ok(Vec::new());
        }
        return Ok(blocks::namespaced(keys.lines(), &lower));
    }
    if spec.literals[0] == "/world" && preceding.is_empty() {
        return super::world::suggestions(source, last);
    }
    if last.starts_with('-') {
        if spec.literals[0] == "clipboard" {
            for [flag, value] in preceding.array_windows() {
                if mask_flag(spec, &flag.text) && !clipboard_mask(source, &value.text)? {
                    return Ok(Vec::new());
                }
            }
        }
        return Ok(spec
            .flags
            .suggest(preceding.iter().map(|word| word.text.as_ref()), last));
    }
    if matches!(spec.literals[0], "/generate" | "/generatebiome") {
        if preceding.iter().any(|arg| !arg.text.starts_with('-')) {
            return Ok(Vec::new());
        }
        return if spec.literals[0] == "/generatebiome" {
            biome_choices(source, false, &[], last)
        } else {
            blocks::pattern(source, last)
        };
    }
    if matches!(spec.literals[0], "/setbiome" | "/replacebiome") {
        return biome_choices(source, spec.literals[0] == "/replacebiome", preceding, last);
    }
    Ok(match spec.literals[0] {
        "load" | "delete" if spec.usage.contains("<schematic>") => schematic::suggest(source, last),
        "/drawsel" | "/fast" | "/" if preceding.is_empty() => {
            literals(super::performance::STATES, last)
        }
        "trace" | "/watchdog" if preceding.is_empty() => {
            literals(super::trace::MODES.iter().copied(), last)
        }
        "/reorder" if preceding.is_empty() => literals(
            crate::edit_session::reorder::Reorder::NAMES.iter().copied(),
            last,
        ),
        "/perf" => {
            let mut words = preceding.iter().filter(|word| word.text != "-h");
            match (words.next(), words.next()) {
                (None, _) => super::performance::suggestions(last),
                (Some(arg), None) if super::performance::effect(&arg.text).is_some() => {
                    literals(super::performance::STATES, last)
                }
                _ => Vec::new(),
            }
        }
        "/pos" if preceding.last().is_some_and(|arg| arg.text == "-s") => selectors(last, false),
        "/sel" => selectors(last, true),
        "lrbuild" if preceding.len() < 2 => blocks::pattern(source, last)?,
        command @ ("/set" | "/replace") => {
            let prior = preceding.iter().map(|arg| arg.text.as_ref());
            if !accepts_pattern(command == "/replace", prior, |mask| {
                valid_mask(source, mask, "[from]")
            })? {
                return Ok(Vec::new());
            }
            let mut choices = blocks::pattern(source, last)?;
            if command == "/replace"
                && preceding.iter().all(|word| word.text == "--")
                && (last.is_empty() || last.starts_with(['#', '!', '$', '%']))
            {
                choices.extend(mask_choices(source, last, true)?);
                choices.sort_unstable();
                choices.dedup();
            }
            choices
        }
        _ if spec.usage.contains("pattern") || spec.usage.contains("<to>") => {
            blocks::pattern(source, last)?
        }
        "remove" if preceding.is_empty() => super::entities::suggestions(last),
        "/registry" => registry(preceding, last, spec.flags),
        "/update" if preceding.is_empty() => super::update::suggest(last),
        _ if spec.usage.contains("mask") => mask_choices(source, last, false)?,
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
        return mask_choices(source, last, false);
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
    let lower = current.to_lowercase();
    if keys.iter().any(|biome| biome.key() == lower) {
        return Vec::new();
    }
    blocks::namespaced(keys.iter().map(Biome::key), &lower)
        .into_iter()
        .filter(|name| !prior.split(',').any(|used| used == name))
        .map(|name| format!("${prior}{name}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_inserts_after_bound_names_and_switches_and_replaces_only_partial_formats() {
        let flags = FlagRules::from_usage("[-f] <filename> [format]");
        let suggest = |input: &str| {
            let args = parse(input, true).unwrap();
            let (last, prior) = args.split_last().unwrap();
            save(input, prior, last, flags)
        };
        for input in ["file", "-f file", "file -f", r#""Two Cubes""#] {
            let choices = suggest(input);
            assert_eq!(choices.start(), input.len(), "{input}");
            assert_eq!(choices.choices().len(), 8);
            assert!(choices.choices().iter().all(|s| s.starts_with(' ')));
        }
        let quoted = suggest(r#""Two C"#);
        assert_eq!(quoted.start(), 0);
        assert!(quoted.choices().iter().any(|s| s == r#""Two C" sponge"#));
        for input in [
            "file sponge",
            "file -f schem",
            "-f file mce",
            "file sponge.2 s",
            "file -f -f",
            "-f",
        ] {
            assert!(suggest(input).choices().is_empty(), "{input}");
        }
        assert_eq!(suggest("file -f MC").choices(), ["mcedit", "mce"]);
        assert_eq!(suggest("file -").choices(), ["-f"]);
        assert_eq!(suggest("file ").choices().len(), 8);
    }

    #[test]
    fn registry_completion_consumes_only_valid_preceding_page_options() {
        let flags = lookup("/registry").unwrap().flags;
        for (input, n) in [
            ("ı", 2),
            ("İT", 2),
            ("BLOCK_TYPE", 0),
            ("-p 2 b", 4),
            ("-p invalid b", 0),
            ("biome_type b", 0),
            ("-- i", 2),
        ] {
            let args = parse(input, true).unwrap();
            let (last, prior) = args.split_last().unwrap();
            assert_eq!(registry(prior, &last.text, flags).len(), n, "{input}");
        }
    }

    #[test]
    fn selectors_only_complete_unconsumed_primary_keys() {
        assert_eq!(selectors("pol", true), ["poly", "polyextend"]);
        assert_eq!(selectors("ſP", false), ["sphere"]);
        assert_eq!(selectors("Lİ", true), ["list"]);
        assert!(selectors("li", false).is_empty());
        for input in ["poly", "POLY", "polyh", "hull", "list", "polyhedron"] {
            assert!(selectors(input, true).is_empty());
            assert!(selectors(input, false).is_empty());
        }
        assert_eq!(
            literals(
                crate::edit_session::reorder::Reorder::NAMES.iter().copied(),
                "faſ"
            ),
            ["fast"]
        );
        assert_eq!(
            literals(super::super::trace::MODES.iter().copied(), "ı"),
            ["inactive"]
        );
    }

    #[test]
    fn converter_prefixes_keep_unicode_and_advance_on_a_bound_remover() {
        use crate::command::{entities, performance};
        for prefix in ["i", "İ", "ı", "İT", "ITEM"] {
            assert_eq!(entities::suggestions(prefix), ["items", "itemframes"]);
        }
        for bound in ["item", "itemframe", "boat", "projectile", "items", "ITEMS"] {
            assert!(entities::suggestions(bound).is_empty());
        }
        for prefix in ["Lİ", "Lı", "Li"] {
            assert_eq!(performance::suggestions(prefix), ["lighting"]);
        }
        for complete in ["LIGHTING", "NEIGHBORS"] {
            assert!(performance::effect(complete).is_some());
            assert!(performance::suggestions(complete).is_empty());
        }
    }

    #[test]
    fn consumed_patterns_and_invalid_source_masks_stop_suggestions() {
        for (prior, set, replace) in [
            ("", true, true),
            ("--", true, true),
            ("-- --", false, false),
            ("stone", false, true),
            ("stone --", false, true),
            ("-- stone", false, true),
            ("stone dirt", false, false),
            ("stone -- dirt", false, false),
            ("🪓", false, false),
            ("'stone' ''", false, false),
        ] {
            let input = if prior.is_empty() {
                "d".to_owned()
            } else {
                format!("{prior} d")
            };
            let args = parse(&input, true).unwrap();
            let (_, preceding) = args.split_last().unwrap();
            let words = preceding.iter().map(|arg| arg.text.as_ref());
            for (replace, expected) in [(false, set), (true, replace)] {
                assert_eq!(
                    accepts_pattern(replace, words.clone(), |mask| Ok(mask == "stone")).unwrap(),
                    expected,
                    "{prior:?}"
                );
            }
        }
    }

    #[test]
    fn supported_switches_depend_on_the_selected_brush() {
        let Handler::Group(children) = lookup("brush").unwrap().handler else {
            panic!()
        };
        for (name, valid, invalid) in [
            ("snow", "-s", "-c"),
            ("biome", "-c", "-s"),
            ("deform", "-ro", "-s"),
        ] {
            let spec = children
                .iter()
                .find(|s| s.literals.contains(&name))
                .unwrap();
            assert_eq!(shape_position(spec, [valid].into_iter()), Some(0));
            assert_eq!(
                shape_position(spec, ["sphere", "2", valid].into_iter()),
                Some(2)
            );
            assert_eq!(shape_position(spec, [invalid].into_iter()), None);
            assert_eq!(
                shape_position(spec, ["sphere", "2", invalid].into_iter()),
                None
            );
        }
    }
    #[test]
    fn mask_completion_requires_a_final_valued_flag() {
        let copy = lookup("/copy").unwrap();
        for word in ["-m", "-em", "-bem"] {
            assert!(mask_flag(copy, word));
        }
        for word in ["-me", "-b", "-xm", "--"] {
            assert!(!mask_flag(copy, word));
        }
        assert!(!mask_flag(lookup("/sphere").unwrap(), "-m"));
    }

    #[test]
    fn noise_and_biome_masks_bind_only_after_complete_values() {
        for term in ["%0", "%1", "%99", "%100"] {
            assert!(chance(term), "{term}");
        }
        for term in ["%", "1", "%-1", "%101", "%1,stone", "%1.5"] {
            assert!(!chance(term), "{term}");
        }
        let keys =
            ["minecraft:desert", "minecraft:plains"].map(|key| Biome::from_key(key).unwrap());
        assert!(biome_list(&keys, "plains,minecraft:desert"));
        for terms in ["", "plaINS", "plains,", "plains,des", ",desert"] {
            assert!(!biome_list(&keys, terms), "{terms}");
        }
        assert_eq!(biome_mask(&keys, "$plaINS"), ["$plains"]);
        assert_eq!(biome_mask(&keys, "$plains,des"), ["$plains,desert"]);
        assert_eq!(biome_mask(&keys, "$:plai"), ["$minecraft:plains"]);
        assert!(biome_mask(&keys, "$minecraft:plains").is_empty());
    }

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
