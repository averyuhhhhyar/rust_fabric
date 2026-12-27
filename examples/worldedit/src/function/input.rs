// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Block inputs shared by patterns, masks and fuzzy random-state choices.
//! A hand or primary position captures a value when the input is parsed.
//! Never memoize those names as stable block IDs in the player's catalog.
mod tag;

use super::{BlockCatalog, Error, Result, block_spec, mask::resolve_properties, split_state};
use crate::{
    math::BlockVector3 as Point,
    util::{
        numbers::integer,
        string::{byte_index, find_matching_close_bracket, split_outside_brackets},
    },
    world::registry::legacy_block,
};
use fabric::java::Java;
use fabric::server::{blocks::StateId, commands::Context, player::Hand};
use std::{collections::HashMap, sync::Arc};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.RegistryEntries",
    name = "disallowed"
)]
fn disallowed(java: &mut Java, state: i32) -> fabric::Result<bool> {}

/// DefaultBlockParser restricts user-supplied literals, including aliases
/// and nested patterns. Block masks and the flora presets are unrestricted.
/// Resolve anyblock lazily after the first successful literal. Never share
/// this permission between arguments, actors or bound brush invocations.
pub(super) enum Access {
    Pattern(Option<bool>),
    Mask,
    Flora,
}

enum Query {
    AnyBlock,
    Banned,
}

impl Access {
    fn validate(
        &mut self,
        arg: Argument<'_>,
        text: &str,
        mut check: impl FnMut(Query) -> Result<bool>,
    ) -> Result<()> {
        let Self::Pattern(granted) = self else {
            return Ok(());
        };
        let any = match *granted {
            Some(value) => value,
            None => {
                let value = check(Query::AnyBlock)?;
                *granted = Some(value);
                value
            }
        };
        if !any && check(Query::Banned)? {
            return Err(arg.invalid(format!(
                "Block '{text}' not allowed (see WorldEdit configuration)."
            )));
        }
        Ok(())
    }
}

type Snapshot = (StateId, Option<Arc<[u8]>>);
pub(super) struct Reader {
    primary: Option<Point>,
    captured: Option<Snapshot>,
    budget: tag::Budget,
    access: Access,
}

pub(super) struct Parsed {
    pub state: StateId,
    pub tag: Option<Arc<[u8]>>,
    /// None fixes every property, as with a legacy ID, hand or pos1.
    /// An ordinary unqualified name has an empty list of fixed properties.
    pub fixed: Option<Vec<String>>,
}

impl Reader {
    pub fn new(primary: Option<Point>, access: Access) -> Self {
        Self {
            primary,
            captured: None,
            budget: tag::Budget::new(),
            access,
        }
    }
    fn position(&mut self, source: &mut Context, arg: Argument<'_>) -> Result<Snapshot> {
        if let Some(sample) = &self.captured {
            return Ok(sample.clone());
        }
        let missing = || arg.invalid("Make a region selection first.");
        let p = self.primary.ok_or_else(missing)?;
        let at = [[p.x, p.y, p.z]];
        let (raw, tag) = if !matches!(self.access, Access::Mask) {
            let row = source.snapshot_points_with_entities(&at)?;
            (row.states[0], row.entities.get(0).cloned())
        } else {
            let mut raw = [-1];
            source.snapshot_points_into(&at, &mut raw)?;
            (raw[0], None)
        };
        let value = (StateId::from_raw(raw).ok_or_else(missing)?, tag);
        self.captured = Some(value.clone());
        Ok(value)
    }

    pub fn read(
        &mut self,
        blocks: &mut BlockCatalog,
        source: &mut Context,
        input: &str,
        arg: Argument<'_>,
    ) -> Result<Parsed> {
        let (raw, suffix) = extra(block_spec(input));
        let mut block = if let Some(name) = legacy(raw) {
            Parsed {
                state: blocks.state(source, name, arg.label())?,
                tag: None,
                fixed: None,
            }
        } else {
            let sections = sections(raw, arg)?;
            let mut block = self.resolve(blocks, source, input, arg, &sections)?;
            if let Some(text) = sections.tag {
                self.budget.apply(source, &mut block, text, input, arg)?;
            }
            block
        };
        self.access.validate(arg, input, |query| {
            Ok(match query {
                Query::AnyBlock => source.has_permission("worldedit:anyblock")?,
                Query::Banned => source.with_java(|java| disallowed(java, block.state.raw()))?,
            })
        })?;
        if block.tag.is_some() || raw.contains('{') {
            if let Some(extra) = suffix.first() {
                return Err(arg.invalid(format!(
                    "NBT data cannot be combined with '|' extra data, found '{extra}'"
                )));
            }
        } else if !suffix.is_empty() || default_payload(raw) {
            self.budget.legacy(source, &mut block, &suffix, arg)?;
        }
        Ok(block)
    }

    fn resolve(
        &mut self,
        blocks: &mut BlockCatalog,
        source: &mut Context,
        input: &str,
        arg: Argument<'_>,
        sections: &Sections<'_>,
    ) -> Result<Parsed> {
        let Sections { ty, props, .. } = *sections;
        let (base, tag, inherited) = match ty.to_ascii_lowercase().as_str() {
            "hand" | "offhand" => {
                let (key, side) = if ty.eq_ignore_ascii_case("hand") {
                    ("hand", Hand::Main)
                } else {
                    ("offhand", Hand::Off)
                };
                if source.player_id()?.is_none() {
                    return Err(arg.invalid(format!("Input '{key}' requires a player!")));
                }
                let key = source
                    .held_item(side)?
                    .unwrap_or_else(|| "minecraft:air".into());
                let Some(id) = source.block_state(&key)? else {
                    let translation =
                        source.with_java(|java| crate::command::description_keys(java, &key))?;
                    let item = translation.trim_end_matches('\n');
                    return Err(arg.invalid(format!("The item '{item}' is not a block.")));
                };
                (id, None, true)
            }
            "pos1" => {
                let (base, tag) = self.position(source, arg)?;
                (base, tag, true)
            }
            _ => {
                let default = match blocks.state(source, ty, arg.label()) {
                    Ok(state) => state,
                    Err(Error::Invalid { .. }) => {
                        return Err(
                            arg.unknown(format!("Block name '{input}' was not recognized."))
                        );
                    }
                    Err(e) => return Err(e),
                };
                (default, None, false)
            }
        };
        let Some(props) = props else {
            return Ok(Parsed {
                state: base,
                tag,
                fixed: (!inherited).then(Vec::new),
            });
        };
        let info = &blocks.info(source, base)?.name;
        let (id, defaults) = split_state(info);
        let properties = source.block_properties(id)?.unwrap_or_default();
        // Resolve each supplied field in order. An invalid first value takes
        // precedence over a duplicate or malformed field later in the string.
        let fixed = fields(props, id, arg, |key, value| {
            if !properties.iter().any(|p| p.name == key) {
                return Ok(None);
            }
            let requested = HashMap::from([(key.to_owned(), value.to_owned())]);
            resolve_properties(&requested, &properties, source, base)
                .map(|v| Some(v.into_iter().next()))
                .map_err(Error::Game)
        })?;
        let request = apply(id, defaults, &fixed);
        let state = if request == *info {
            base
        } else {
            source
                .block_state(&request)?
                .ok_or_else(|| arg.unknown(format!("Block name '{input}' was not recognized.")))?
        };
        Ok(Parsed {
            state,
            tag,
            fixed: (!inherited).then_some(fixed),
        })
    }
}

/// BlocksMaskParser only replaces NoMatchException. Format and actor
/// failures retain the original diagnostic, even inside a negated list.
#[derive(Clone, Copy)]
pub(super) enum Argument<'a> {
    Pattern(&'a str),
    Mask(&'a str, &'a str),
}
impl<'a> Argument<'a> {
    fn label(self) -> &'a str {
        match self {
            Self::Pattern(name) | Self::Mask(name, _) => name,
        }
    }
    fn invalid(self, reason: impl Into<String>) -> Error {
        let expected = match self {
            Self::Pattern(_) => "any pattern",
            Self::Mask(..) => "any mask",
        };
        Error::bad_value(self.label(), reason, expected)
    }
    fn unknown(self, reason: String) -> Error {
        match self {
            Self::Mask(_, term) => self.invalid(format!("No match for '{term}'.")),
            Self::Pattern(_) => self.invalid(reason),
        }
    }
}

pub(crate) fn legacy(input: &str) -> Option<&'static str> {
    let (number, data) = input.split_once(':').unwrap_or((input, "0"));
    if let Some(id) = integer(number) {
        return legacy_block(id, integer(data)?);
    }
    if input.len() > 10 {
        return None;
    }
    Some(match input.to_ascii_lowercase().as_str() {
        "white" => "minecraft:white_wool",
        "black" => "minecraft:black_wool",
        "blue" => "minecraft:blue_wool",
        "brown" => "minecraft:brown_wool",
        "cyan" => "minecraft:cyan_wool",
        "gray" | "grey" => "minecraft:gray_wool",
        "green" => "minecraft:green_wool",
        "light_blue" | "lightblue" => "minecraft:light_blue_wool",
        "light_gray" | "light_grey" | "lightgray" | "lightgrey" => "minecraft:light_gray_wool",
        "lime" => "minecraft:lime_wool",
        "magenta" => "minecraft:magenta_wool",
        "orange" => "minecraft:orange_wool",
        "pink" => "minecraft:pink_wool",
        "purple" => "minecraft:purple_wool",
        "yellow" => "minecraft:yellow_wool",
        "red" => "minecraft:red_wool",
        _ => return None,
    })
}

#[derive(Debug, PartialEq)]
struct Sections<'a> {
    ty: &'a str,
    props: Option<&'a str>,
    tag: Option<&'a str>,
}

fn sections<'a>(input: &'a str, arg: Argument<'_>) -> Result<Sections<'a>> {
    let mut cursor = input.find(['[', '{']).unwrap_or(input.len());
    let ty = &input[..cursor];
    let mut take = |opening: u8| -> Result<Option<&'a str>> {
        if input.as_bytes().get(cursor) != Some(&opening) {
            return Ok(None);
        }
        let index = input[..cursor].encode_utf16().count();
        let state = opening == b'[';
        if cursor + 1 == input.len() {
            let mark = if state { "bracket" } else { "brace" };
            return Err(arg.invalid(format!("Invalid format. Hanging {mark} at '{index}'.")));
        }
        let end = find_matching_close_bracket(input, index)
            .and_then(|n| byte_index(input, n))
            .ok_or_else(|| {
                arg.invalid(if state {
                    "State is missing trailing ']'"
                } else {
                    "NBT is missing trailing '}'"
                })
            })?;
        let body = if state {
            &input[cursor + 1..end]
        } else {
            &input[cursor..=end]
        };
        cursor = end + 1;
        Ok(Some(body))
    };
    let props = take(b'[')?;
    let tag = take(b'{')?;
    let tail = &input[cursor..];
    if !tail.is_empty() {
        let reason = match tail.as_bytes()[0] {
            b'[' if props.is_none() => {
                format!("Block state must come before NBT data, found '{tail}'")
            }
            b'[' => format!("Only one block state section is allowed, found '{tail}'"),
            b'{' => format!("Only one NBT section is allowed, found '{tail}'"),
            _ => format!("Unexpected text after block: '{tail}'"),
        };
        return Err(arg.unknown(reason));
    }
    if ty.is_empty() {
        return Err(arg.invalid(format!("Missing block type in '{input}'")));
    }
    Ok(Sections { ty, props, tag })
}

/// Keep the four display lines, preserving interior blanks. Trim before
/// truncating so that a fifth, ignored line still preserves a blank fourth.
fn extra(input: &str) -> (&str, Vec<&str>) {
    if !input.contains([';', '|']) {
        return (input, Vec::new());
    }
    let mut parts = split_outside_brackets(input, |c| matches!(c, ';' | '|'));
    let head = parts.remove(0);
    while parts.last() == Some(&"") {
        parts.pop();
    }
    parts.truncate(4);
    (head, parts)
}

/// Spawners and player heads receive a payload even without any suffix.
/// Names in the game registry are canonical, but a hand, legacy numeric ID or
/// position can resolve to either. Skip this call for ordinary block names.
fn default_payload(raw: &str) -> bool {
    let name = raw.split_once('[').map_or(raw, |p| p.0);
    let key = name.split_once(':').map_or(name, |p| p.1);
    [
        "spawner",
        "player_head",
        "player_wall_head",
        "hand",
        "offhand",
        "pos1",
    ]
    .iter()
    .any(|id| key.eq_ignore_ascii_case(id))
        || integer(name.split(':').next().unwrap_or_default()).is_some()
}

fn fields(
    raw: &str,
    id: &str,
    arg: Argument<'_>,
    mut resolve: impl FnMut(&str, &str) -> Result<Option<Option<String>>>,
) -> Result<Vec<String>> {
    let tokens = raw.trim_end_matches(',');
    if tokens.is_empty() && !raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut fixed = Vec::new();
    for field in tokens.split(',') {
        let malformed = || arg.invalid(format!("Bad state format in {field}"));
        let (key, value) = field
            .trim_end_matches('=')
            .split_once('=')
            .ok_or_else(malformed)?;
        if value.contains('=') {
            return Err(malformed());
        }
        if fixed
            .iter()
            .any(|pair: &String| pair.split_once('=').is_some_and(|p| p.0 == key))
        {
            return Err(arg.invalid(format!("Duplicate property: {key}")));
        }
        let entry = resolve(key, value)?
            .ok_or_else(|| arg.unknown(format!("Unknown property '{key}' for block '{id}'")))?
            .ok_or_else(|| arg.unknown(format!("Unknown value '{value}' for property '{key}'")))?;
        fixed.push(entry);
    }
    Ok(fixed)
}

fn apply(id: &str, defaults: &str, fixed: &[String]) -> String {
    if defaults.is_empty() {
        return id.to_owned();
    }
    let mut text = format!("{id}[");
    for (i, pair) in defaults.split(',').enumerate() {
        if i != 0 {
            text.push(',')
        }
        let key = pair.split_once('=').map(|p| p.0);
        let value = fixed
            .iter()
            .find(|item| item.split_once('=').map(|p| p.0) == key);
        text.push_str(value.map_or(pair, String::as_str));
    }
    text.push(']');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reason<T>(r: Result<T>) -> String {
        if let Err(Error::Invalid { reason, .. }) = r {
            reason
        } else {
            panic!("missing diagnostic")
        }
    }

    #[test]
    fn aliases_include_java_numbers_and_exact_legacy_metadata() {
        for (input, expected) in [
            ("1", "minecraft:stone"),
            ("+１", "minecraft:stone"),
            ("０１:０", "minecraft:stone"),
            ("35:14", "minecraft:red_wool"),
            ("GREY", "minecraft:gray_wool"),
            ("lightGrey", "minecraft:light_gray_wool"),
            ("Light_Blue", "minecraft:light_blue_wool"),
            ("17:4", "minecraft:oak_log[axis=x]"),
        ] {
            assert_eq!(legacy(input), Some(expected), "{input}")
        }
        for malformed in [
            "17:16",
            "17:-1",
            "2147483648",
            "minecraft:1",
            "1:bad",
            "red[]",
            "1[x=y]",
        ] {
            assert_eq!(legacy(malformed), None, "{malformed}");
        }
    }

    #[test]
    fn legacy_lines_retain_internal_blanks_and_nested_separators() {
        for (literal, lines) in [
            ("oak_sign|", vec![]),
            ("oak_sign|a;b|c|d|e", vec!["a", "b", "c", "d"]),
            ("oak_sign|a;b|c||e", vec!["a", "b", "c", ""]),
            ("oak_sign||b;;", vec!["", "b"]),
            ("oak_sign|a[b;c]|α🙂", vec!["a[b;c]", "α🙂"]),
        ] {
            assert_eq!(extra(literal), ("oak_sign", lines));
        }
        for name in [
            "52",
            "144:0",
            "player_head[rotation=8]",
            "minecraft:spawner",
            "HAND",
            "PoS1",
        ] {
            assert!(default_payload(name));
        }
        for name in [
            "light_gray",
            "stone",
            "oak_sign",
            "zombie_head",
            "creeper_head",
        ] {
            assert!(!default_payload(name));
        }
    }

    #[test]
    fn compound_bounds_keep_quoted_delimiters_and_defer_syntax_errors() {
        let arg = Argument::Pattern("<pattern>");
        let literal = r#"chest[facing=east]{a:"🙂;|}",b:[B;1b,2b]}"#;
        assert_eq!(extra(literal), (literal, Vec::new()));
        assert_eq!(
            sections(literal, arg).unwrap(),
            Sections {
                ty: "chest",
                props: Some("facing=east"),
                tag: Some(r#"{a:"🙂;|}",b:[B;1b,2b]}"#)
            }
        );
        assert_eq!(extra("barrel{a:1}|;"), ("barrel{a:1}", Vec::new()));
        assert_eq!(extra("chest{a:1}|;foo"), ("chest{a:1}", vec!["", "foo"]));
        assert_eq!(sections("bad{}", arg).unwrap().tag, Some("{}"));
        for (value, error) in [
            (
                "chest[facing=east]{",
                "Invalid format. Hanging brace at '18'.",
            ),
            ("chest{X:1", "NBT is missing trailing '}'"),
            (
                "stone{X:1}{Y:2}",
                "Only one NBT section is allowed, found '{Y:2}'",
            ),
            (
                "stone{X:1}[q=w]",
                "Block state must come before NBT data, found '[q=w]'",
            ),
            ("stone{X:1}other", "Unexpected text after block: 'other'"),
        ] {
            assert_eq!(reason(sections(value, arg)), error, "{value}");
        }
    }

    #[test]
    fn sections_count_utf16_units_and_keep_the_invalid_suffix() {
        assert_eq!(
            sections("oak_log[axis=z]", Argument::Pattern("test")).unwrap(),
            Sections {
                ty: "oak_log",
                props: Some("axis=z"),
                tag: None
            }
        );
        for (input, error) in [
            ("[", "Invalid format. Hanging bracket at '0'."),
            ("🙂[", "Invalid format. Hanging bracket at '2'."),
            ("oak_log[axis=x", "State is missing trailing ']'"),
            ("[]", "Missing block type in '[]'"),
            (
                "stone[a=b]trailing",
                "Unexpected text after block: 'trailing'",
            ),
            (
                "stone[a=b][c=d]",
                "Only one block state section is allowed, found '[c=d]'",
            ),
        ] {
            assert_eq!(reason(sections(input, Argument::Pattern("test"))), error)
        }
    }

    #[test]
    fn masks_preserve_syntax_and_rewrite_only_unknown_blocks_or_properties() {
        let arg = Argument::Mask("<mask>", "stone,oak_log[axis=X]");
        let bad = fields("axis=X", "minecraft:oak_log", arg, |_, _| Ok(Some(None)));
        assert_eq!(reason(bad), "No match for 'stone,oak_log[axis=X]'.");
        let duplicate = fields("axis=x,axis=z", "minecraft:oak_log", arg, |_, _| {
            Ok(Some(Some("axis=x".into())))
        });
        assert_eq!(reason(duplicate), "Duplicate property: axis");
        assert_eq!(
            reason(sections("oak_log[", arg)),
            "Invalid format. Hanging bracket at '7'."
        );
        assert_eq!(
            reason(sections("oak_log[]extra", arg)),
            "No match for 'stone,oak_log[axis=X]'."
        );
    }

    #[test]
    fn only_user_literals_consult_the_active_permissions_and_config() {
        let arg = Argument::Pattern("<pattern>");
        for mut mode in [Access::Mask, Access::Flora] {
            mode.validate(arg, "bedrock", |_| panic!("unexpected config query"))
                .unwrap();
        }
        let mut granted = Access::Pattern(None);
        granted
            .validate(arg, "bedrock", |q| {
                assert!(matches!(q, Query::AnyBlock));
                Ok(true)
            })
            .unwrap();
        granted
            .validate(arg, "7", |_| panic!("already permitted"))
            .unwrap();
        let mut denied = Access::Pattern(None);
        denied.validate(arg, "stone", |_| Ok(false)).unwrap();
        for input in ["7", "bedrock", "hand", "pos1"] {
            let result = denied.validate(arg, input, |q| {
                assert!(matches!(q, Query::Banned));
                Ok(true)
            });
            assert_eq!(
                reason(result),
                format!("Block '{input}' not allowed (see WorldEdit configuration).")
            );
        }
    }

    #[test]
    fn failed_permission_and_registry_queries_never_grant_access() {
        let mut mode = Access::Pattern(None);
        let arg = Argument::Pattern("<pattern>");
        let fail = || Error::message("config missing");
        assert!(mode.validate(arg, "7", |_| Err(fail())).is_err());
        assert!(
            mode.validate(arg, "7", |q| match q {
                Query::AnyBlock => Ok(false),
                Query::Banned => Err(fail()),
            })
            .is_err()
        );
        assert!(
            mode.validate(arg, "7", |q| {
                assert!(matches!(q, Query::Banned));
                Ok(true)
            })
            .is_err()
        );
    }

    #[test]
    fn explicit_state_properties_override_only_matching_keys() {
        let parse = |s: &str| {
            fields(
                s,
                "minecraft:oak_stairs",
                Argument::Pattern("test"),
                |k, v| {
                    if k != "half" {
                        return Ok(None);
                    }
                    Ok(Some((v == "top").then(|| "half=top".to_owned())))
                },
            )
        };
        for expr in ["half=top", "half=top=", "half=top,,"] {
            let changes = parse(expr).unwrap();
            assert_eq!(
                apply(
                    "oak_stairs",
                    "facing=east,half=bottom,waterlogged=false",
                    &changes
                ),
                "oak_stairs[facing=east,half=top,waterlogged=false]"
            );
        }
        for (s, error) in [
            ("", "Bad state format in "),
            ("half=top,half=top", "Duplicate property: half"),
            ("half=A,half=top", "Unknown value 'A' for property 'half'"),
            (
                "Half=top",
                "Unknown property 'Half' for block 'minecraft:oak_stairs'",
            ),
            ("half=", "Bad state format in half="),
            ("half=x=y", "Bad state format in half=x=y"),
        ] {
            assert_eq!(reason(parse(s)), error);
        }
    }
}
