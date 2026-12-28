// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GeneralCommands.RegistrySearcher. Search canonical keys before resolving
//! any names. Tags and feature registries can change on a data pack reload.
use super::{
    Arguments, Call,
    feature::Kind,
    feedback::{PRIMARY, rich},
    pagination::Page,
};
use crate::{Error, Result};
use fabric::{
    java::{JObject, Java},
    server::chat::Click,
};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.RegistryEntries",
    name = "keys",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;)Ljava/lang/String;"
)]
pub(super) fn keys(java: &mut Java, level: &JObject<'_>, name: &str) -> fabric::Result<String> {}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.RegistryEntries",
    name = "descriptions"
)]
pub(super) fn descriptions(java: &mut Java, ids: &str) -> fabric::Result<String> {}

pub(super) const NAMES: &[&str] = &[
    "biome_tag",
    "biome_type",
    "block_tag",
    "block_type",
    "configured_feature_type",
    "entity_type",
    "fluid_tag",
    "fluid_type",
    "game_mode",
    "item_tag",
    "item_type",
    "registry",
    "structure_type",
    "tree_type",
    "weather_type",
];

pub(super) fn name(raw: &str) -> Result<&'static str> {
    if raw.is_empty() {
        return Err(Error::usage("Not enough arguments."));
    }
    NAMES
        .iter()
        .copied()
        .find(|s| s.eq_ignore_ascii_case(raw))
        .ok_or_else(|| {
            Error::bad_value(
                "<registry>",
                format!("Not a valid registry: {raw}"),
                "any registry",
            )
        })
}

struct Query<'a> {
    registry: &'a str,
    text: String,
    page: i32,
}

impl<'q> Query<'q> {
    fn parse(args: &mut Arguments<'q>) -> Result<Self> {
        let registry = args.required("<registry>")?;
        let page = args.page();
        let mut text = args.next().unwrap_or("*").to_string();
        while let Some(word) = args.next() {
            text.push('_');
            text.push_str(word);
        }
        if text.is_empty()
            || !text
                .bytes()
                .all(|c| matches!(c,b'a'..=b'z'|b'0'..=b'9'|b'_'|b':'|b'?'|b'*'|b'/'))
        {
            // The pinned translation leaves this argument unsubstituted.
            return Err(Error::message("Invalid registry key: {0}"));
        }
        Ok(Self {
            registry,
            page,
            text,
        })
    }

    fn display<'a>(&self, call: &mut Call, ids: impl Iterator<Item = &'a str>) -> Result<()> {
        let mut results = ids.filter(|s| matches(&self.text, s)).collect::<Vec<_>>();
        results.sort_unstable();
        results.dedup();
        let Some(page) = Page::select(call, self.page, results.len())? else {
            return Ok(());
        };
        let ids = &results[page.range()];
        let keys = match self.registry {
            "item_type" => call
                .source
                .with_java(|java| super::search::description_keys(java, &ids.join("\n")))?,
            "block_type" => call
                .source
                .with_java(|java| descriptions(java, &ids.join("\n")))?,
            "biome_type" => ids
                .iter()
                .map(|s| format!("biome.{}", s.replace([':', '/'], ".")))
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };
        let title = if self.text == "*" {
            "Registry contents".to_owned()
        } else {
            format!("Search results for '{}'", self.text)
        };
        let command = format!("//registry {} -p %page% {}", self.registry, self.text);
        let mut keys = keys.lines();
        let rows = ids.iter().map(|id| {
            let span = rich(id, PRIMARY).click(Click::Copy(id));
            [if let Some(key) = keys.next() {
                span.hover_translatable(key)
            } else {
                span
            }]
        });
        page.reply(call, &title, &command, rows)
    }
}

// Registry keys are ASCII. A plain query is a substring. If a wildcard is
// present the expression must match the entire key, including its namespace.
fn matches(query: &str, id: &str) -> bool {
    if !query.contains(['*', '?']) {
        return id.contains(query);
    }
    let (pattern, value) = (query.as_bytes(), id.as_bytes());
    let (mut p, mut i) = (0, 0);
    let mut star = None;
    while i < value.len() {
        match pattern.get(p) {
            Some(b'*') => {
                p += 1;
                star = Some((p, i));
            }
            Some(&c) if c == b'?' || c == value[i] => {
                p += 1;
                i += 1;
            }
            _ => {
                let Some((resume, at)) = star else {
                    return false;
                };
                i = at + 1;
                p = resume;
                star = Some((p, i));
            }
        }
    }
    pattern[p..].iter().all(|&c| c == b'*')
}

pub(super) fn search(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let query = Query::parse(args)?;
    let data = match query.registry {
        "registry" => return query.display(call, NAMES.iter().copied()),
        "game_mode" => {
            return query.display(
                call,
                ["adventure", "creative", "spectator", "survival"].into_iter(),
            );
        }
        "weather_type" => {
            return query.display(call, ["clear", "rain", "thunder_storm"].into_iter());
        }
        // CoreMcMod currently leaves both WorldEdit fluid registries empty.
        "fluid_tag" | "fluid_type" => return query.display(call, std::iter::empty()),
        "block_type" => {
            let ids = call.source.blocks()?;
            return query.display(call, ids.keys());
        }
        "item_type" => {
            let ids = call.source.items()?;
            return query.display(call, ids.keys());
        }
        "biome_type" => {
            let ids = call.source.biomes()?;
            return query.display(call, ids.iter().map(|b| b.key()));
        }
        "tree_type" => Kind::Tree.keys(call.source)?,
        "configured_feature_type" => Kind::Feature.keys(call.source)?,
        "structure_type" => Kind::Structure.keys(call.source)?,
        name => call
            .source
            .with_level_java(|java, level| keys(java, level, name))?,
    };
    query.display(call, data.lines())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::arguments::FlagRules;
    #[test]
    fn literal_and_wildcard_queries_use_different_anchors() {
        for q in [
            "stone",
            "*stone",
            "*s?one",
            "minecraft:st?ne",
            "**stone*",
            "?*:*",
        ] {
            assert!(matches(q, "minecraft:stone"), "{q}");
        }
        for q in ["st?ne", "?tone", "*ston", "*stone?", "minecraft:??"] {
            assert!(!matches(q, "minecraft:stone"), "{q}");
        }
        assert!(matches("a*b*c?", "abbcbca"));
    }
    #[test]
    fn variable_query_consumes_late_flags() {
        const RULES: FlagRules = FlagRules::from_usage("<registry> [-p <page>] [queryBits...]");
        let parse = |args: &'static str| {
            Query::parse(&mut Arguments::parse_list(
                args.split_whitespace(),
                RULES,
                Some(name),
            )?)
        };
        let q = parse("BLOCK_TYPE -p 2 dark oak").unwrap();
        assert_eq!(
            (q.registry, q.page, q.text.as_str()),
            ("block_type", 2, "dark_oak")
        );
        assert_eq!(parse("-p 2 registry").unwrap().text, "*");
        for args in [
            "item_type stone -p 2",
            "registry -p 2 -p 1",
            "registry Unknown",
            "unknown key",
        ] {
            assert!(parse(args).is_err(), "{args}");
        }
    }
}
