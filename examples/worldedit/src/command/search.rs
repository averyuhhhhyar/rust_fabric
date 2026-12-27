// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GeneralCommands.ItemSearcher matches IDs before resolving the localized
//! names of the requested page. Registry order can differ from key order.
use super::{
    Arguments, Call,
    arguments::integer,
    feedback::{PURPLE, rich},
    pagination::Page,
};
use crate::{Error, Result, internal::command::escape};
use fabric::{java::Java, server::chat::RichSpan};

#[fabric::java_method(class = "dev.rustfabric.worldedit.ItemDescriptions", name = "keys")]
pub(super) fn description_keys(java: &mut Java, ids: &str) -> fabric::Result<String> {}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Scope {
    All,
    Blocks,
    Items,
}

impl Scope {
    fn parse(query: &str, blocks: bool, items: bool) -> Result<Self> {
        if query.encode_utf16().take(3).count() < 3 {
            return Err(Error::message("Enter a longer search string (len > 2)."));
        }
        match (blocks, items) {
            (true, true) => Err(Error::message(
                "You cannot use both the 'b' and 'i' flags simultaneously.",
            )),
            (true, false) => Ok(Self::Blocks),
            (false, true) => Ok(Self::Items),
            _ => Ok(Self::All),
        }
    }

    fn results<'a>(
        self,
        query: &str,
        ids: impl Iterator<Item = &'a str>,
        is_block: impl Fn(&str) -> bool,
    ) -> Vec<&'a str> {
        let search = query.replace(' ', "_");
        let mut results = ids
            .filter(|id| {
                id.contains(&search)
                    && (self == Self::All || is_block(id) == (self == Self::Blocks))
            })
            .collect::<Vec<_>>();
        results.sort_unstable();
        results
    }

    fn command(self, query: &str) -> String {
        let flags = match self {
            Self::Blocks => "-b ",
            Self::Items => "-i ",
            Self::All => "",
        };
        format!("/searchitem {flags}-p %page% {}", escape(query))
    }
}

pub(super) fn search_item(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let number = args
        .option('p')
        .map_or(Ok(1), |n| integer(n, "[-p <page>]"))?;
    let mut query = args.required("<query...>")?.to_owned();
    while let Some(word) = args.next() {
        query.push(' ');
        query.push_str(word);
    }
    let scope = Scope::parse(&query, args.flag('b'), args.flag('i'))?;
    let items = call.source.items()?;
    let blocks = if scope == Scope::All {
        None
    } else {
        Some(call.source.blocks()?)
    };
    let entries = scope.results(&query, items.keys(), |id| {
        blocks.is_some_and(|blocks| blocks.id(id).is_some())
    });
    let Some(page) = Page::select(call, number, entries.len())? else {
        return Ok(());
    };
    let ids = &entries[page.range()];
    let keys = call
        .source
        .with_java(|java| description_keys(java, &ids.join("\n")))?;
    let names = keys.lines().collect::<Vec<_>>();
    if names.len() != ids.len() {
        return Err(Error::message("Missing item description."));
    }
    let labels = ids.iter().map(|id| format!(" ({id})")).collect::<Vec<_>>();
    let rows = names.into_iter().zip(&labels).map(|(key, label)| {
        [
            RichSpan::translatable(key).color(PURPLE),
            rich(label, PURPLE),
        ]
    });
    page.reply(
        call,
        &format!("Search results for '{query}'"),
        &scope.command(&query),
        rows,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_is_case_sensitive_and_returns_sorted_registry_keys() {
        let ids = ["test:pine_log", "minecraft:pine_log", "test:pine_log_piece"];
        let is_block = |id: &str| id.ends_with("_log");
        assert_eq!(
            Scope::All.results("pine log", ids.into_iter(), is_block),
            [ids[1], ids[0], ids[2]]
        );
        assert_eq!(
            Scope::Items.results("pine", ids.into_iter(), is_block),
            [ids[2]]
        );
        assert_eq!(
            Scope::Blocks.results("pine", ids.into_iter(), is_block),
            [ids[1], ids[0]]
        );
        assert!(
            Scope::All
                .results("Pine", ids.into_iter(), is_block)
                .is_empty()
        );
    }

    #[test]
    fn flags_apply_after_java_length_check_and_links_escape_the_whole_query() {
        assert!(
            matches!(Scope::parse("🪓",true,true),Err(Error::User(s)) if s.starts_with("Enter"))
        );
        assert_eq!(Scope::parse("🪓x", false, true).unwrap(), Scope::Items);
        assert!(Scope::parse("abc", true, true).is_err());
        assert_eq!(
            Scope::Blocks.command("red stone"),
            r#"/searchitem -b -p %page% "red stone""#
        );
    }
}
