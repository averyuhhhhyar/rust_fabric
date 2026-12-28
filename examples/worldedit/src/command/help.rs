// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! PrintCommandHelp, CommandListBox and the Piston command usage view.
//! Descriptions come from the pinned source. Only registered handlers are listed.
mod entries;

use super::{
    Arguments, Call, Handler, Spec, catalog,
    feedback::{ACCENT, ERROR, GRAY, rich, span, usage_parts},
    lookup,
    pagination::Page,
};
use crate::Result;
use fabric::server::chat::{Click, RichSpan};

struct Entry {
    path: &'static str,
    summary: &'static str,
    footer: &'static str,
    parts: &'static [Part],
}

/// Argument label or indented switch, optional default and description.
struct Part(&'static str, Option<&'static str>, &'static str);

fn entry(path: &str) -> Option<&'static Entry> {
    let index = entries::ENTRIES
        .binary_search_by(|row| row.path.cmp(path))
        .ok()?;
    Some(&entries::ENTRIES[index])
}

// Keep the original literal-first precedence (for example size vs /size).
// Only the new /re settings alias conflicts with a pre-existing shorthand.
fn detect(input: &str) -> Option<&'static Spec> {
    if input == "/re" {
        return lookup("re");
    }
    lookup(input).or_else(|| match input.strip_prefix('/') {
        Some(less) => lookup(less),
        None => lookup(&format!("/{input}")),
    })
}

fn path(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent} {name}")
    }
}

// Some Piston subcommands come after positional arguments. They share a
// handler with the parent, but keep their own usage, description and visibility.
#[derive(Clone, Copy)]
enum Topic {
    Route(&'static Spec),
    Inline {
        name: &'static str,
        before: &'static str,
        after: &'static str,
    },
}

impl Topic {
    fn name(self) -> &'static str {
        match self {
            Self::Route(spec) => spec.literals[0],
            Self::Inline { name, .. } => name,
        }
    }

    fn permitted(self, call: &mut Call) -> fabric::Result<bool> {
        match self {
            Self::Route(spec) => spec.permitted(call.source),
            Self::Inline { name: "item", .. } => call.source.has_permission("worldedit:brush.item"),
            Self::Inline { .. } => Ok(true),
        }
    }

    fn children(self) -> impl Iterator<Item = Self> + Clone {
        const OPERATIONS: &[(&str, &str)] = &[
            ("forest", "<type>"),
            ("item", "<item> [direction]"),
            ("set", "<pattern>"),
        ];
        let routes = if let Self::Route(spec) = self
            && let Handler::Group(routes) = spec.handler
        {
            routes
        } else {
            &[]
        };
        let (before, inline): (&str, &[(&str, &str)]) = match self.name() {
            "/expand" => ("", &[("vert", "")]),
            "apply" => ("<shape> [radius]", OPERATIONS),
            "paint" => ("<shape> [radius] [density]", OPERATIONS),
            _ => ("", &[]),
        };
        routes
            .iter()
            .map(Self::Route)
            .chain(inline.iter().map(move |&(name, after)| Self::Inline {
                name,
                before,
                after,
            }))
    }

    // HelpGenerator keeps only the arguments preceding a selected child
    // and skips the alternatives from that point on.
    fn usage(self, path: &'static str) -> impl Iterator<Item = &'static str> {
        let parts = match self {
            Self::Route(spec) => {
                let suffix = match self.name() {
                    "apply" => "<shape> [radius] <forest|item|set>",
                    "paint" => "<shape> [radius] [density] <forest|item|set>",
                    _ => spec.usage,
                };
                [path, suffix, "", ""]
            }
            Self::Inline {
                name,
                before,
                after,
            } => {
                let parent = path.rsplit_once(' ').map_or("", |(p, _)| p);
                [parent, before, name, after]
            }
        };
        parts.into_iter().filter(|part| !part.is_empty())
    }
}

fn list(
    call: &mut Call,
    root: &str,
    page: i32,
    parent: &str,
    commands: impl Iterator<Item = Topic>,
) -> Result<()> {
    let mut visible = Vec::new();
    for command in commands {
        if command.permitted(call)? {
            visible.push(command.name());
        }
    }
    visible.sort_by_key(|name| name.trim_start_matches('/'));
    let window = Page::help(page, visible.len(), call.is_player)?;
    let mut navigation = format!("{root} -s -p %page%");
    let title = if parent.is_empty() {
        String::from("RustEdit Help")
    } else {
        navigation.push_str(&format!(" /{parent}"));
        format!("Subcommands: /{parent}")
    };
    let mut rows = Vec::new();
    for &name in &visible[window.range()] {
        let key = path(parent, name);
        let description = entry(&key).map_or("", |e| e.summary);
        let invocation = format!("/{key}");
        let help = format!("{root} {invocation}");
        rows.push((name, invocation, help, description));
    }
    window.reply(
        call,
        &title,
        &navigation,
        rows.iter().map(|(name, invocation, help, description)| {
            [
                rich("? ", GRAY)
                    .click(Click::Run(help))
                    .hover("Additional Help", None),
                rich(if parent.is_empty() { invocation } else { name }, ACCENT)
                    .click(Click::Suggest(invocation))
                    .hover("Click to select", None),
                RichSpan::new(": "),
                RichSpan::new(description),
            ]
        }),
    )
}

fn syntax(out: &mut Vec<RichSpan<'static>>, usage: &'static str) {
    let mut words = Vec::new();
    usage_parts(usage, &mut words);
    for word in words {
        let color = match word.color {
            Some(ERROR) | None => GRAY,
            Some(c) => c,
        };
        out.push(rich(word.text, color));
    }
}

fn body(command: Topic, key: &str) -> Vec<RichSpan<'static>> {
    let Some(doc) = entry(key) else {
        return Vec::new();
    };
    let mut out = vec![
        rich(doc.summary, GRAY),
        rich("\nUsage: ", GRAY),
        rich("/", ACCENT),
    ];
    for (i, part) in command.usage(doc.path).enumerate() {
        if i > 0 {
            out.push(rich(" ", GRAY));
        }
        syntax(&mut out, part);
    }
    for flags in [false, true] {
        let mut header = true;
        for Part(label, default, description) in doc
            .parts
            .iter()
            .filter(|part| part.0.starts_with("  -") == flags)
        {
            out.push(rich("\n", GRAY));
            if header {
                out.push(rich(if flags { "Flags:\n" } else { "Arguments:\n" }, GRAY));
                header = false;
            }
            if flags {
                out.push(rich(label, ACCENT));
            } else {
                out.push(rich("  ", GRAY));
                syntax(&mut out, label);
            }
            if let Some(value) = default {
                out.extend([
                    rich(" (defaults to ", GRAY),
                    rich(value, GRAY),
                    rich(")", GRAY),
                ]);
            }
            out.extend([rich(": ", GRAY), rich(description, GRAY)]);
        }
    }
    if !doc.footer.is_empty() {
        out.push(rich("\n", GRAY));
        out.push(rich(doc.footer, GRAY));
    }
    out
}

fn usage(call: &mut Call, root: &str, command: Topic, key: &str, name: &str) -> Result<()> {
    let title = format!("Help for {name}");
    let list = format!("{root} -s {name}");
    let mut out: Vec<RichSpan<'_>> = body(command, key);
    if command.children().next().is_some() {
        out.extend([
            RichSpan::new("\n"),
            rich("> ", GRAY),
            rich("List Subcommands", ACCENT)
                .italic()
                .click(Click::Run(&list))
                .hover("List all subcommands of this command", None),
        ]);
    }
    Page::help(1, 1, true)?.reply(call, &title, "", std::iter::once(out))
}

pub(super) fn show(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let root = if call.child_command {
        "/rustedit help"
    } else {
        "//help"
    };
    let page = args.page();
    let Some(first) = args.next() else {
        return list(
            call,
            root,
            page,
            "",
            catalog::COMMANDS.iter().map(Topic::Route),
        );
    };
    let Some(mut current) = detect(first).map(Topic::Route) else {
        call.source.reply_styled(&[
            span("The command '", ERROR),
            span(first, ERROR),
            span("' could not be found.", ERROR),
        ])?;
        return Ok(());
    };
    let mut key = current.name().to_owned();
    while let Some(name) = args.next() {
        let parent = format!("/{key}");
        let children = current.children();
        if children.clone().next().is_none() {
            call.source.reply_styled(&[
                span("'", ERROR),
                span(&parent, ERROR),
                span("' has no sub-commands. (Maybe '", ERROR),
                span(name, ERROR),
                span("' is for a parameter?)", ERROR),
            ])?;
            // The upstream error branch omits the leading slash from the title.
            return usage(call, root, current, &key, &key);
        }
        let Some(child) = children.clone().find(|child| child.name() == name) else {
            call.source.reply_styled(&[
                span("The sub-command '", ERROR),
                span(name, ERROR),
                span("' under '", ERROR),
                span(&parent, ERROR),
                span("' could not be found.", ERROR),
            ])?;
            return list(call, root, page, &key, children);
        };
        current = child;
        key = path(&key, name);
    }
    if args.flag('s') && current.children().next().is_some() {
        return list(call, root, page, &key, current.children());
    }
    usage(call, root, current, &key, &format!("/{key}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_path_has_one_source_description() {
        assert!(entries::ENTRIES.windows(2).all(|p| p[0].path < p[1].path));
        fn check(parent: &str, topic: Topic) {
            let key = path(parent, topic.name());
            assert!(entry(&key).is_some(), "{key}");
            for child in topic.children() {
                check(&key, child);
            }
        }
        for command in catalog::COMMANDS {
            check("", Topic::Route(command));
        }
    }

    #[test]
    fn inline_paths_retain_parent_arguments_before_the_child() {
        for (key, expected) in [
            ("/expand vert", "/expand vert"),
            (
                "brush apply item",
                "brush apply <shape> [radius] item <item> [direction]",
            ),
            (
                "brush paint set",
                "brush paint <shape> [radius] [density] set <pattern>",
            ),
            (
                "brush paint forest",
                "brush paint <shape> [radius] [density] forest <type>",
            ),
        ] {
            let mut words = key.split(' ');
            let mut topic = Topic::Route(detect(words.next().unwrap()).unwrap());
            for name in words {
                topic = topic.children().find(|child| child.name() == name).unwrap();
            }
            assert!(topic.children().next().is_none());
            assert_eq!(topic.usage(key).collect::<Vec<_>>().join(" "), expected);
        }
    }

    #[test]
    fn one_optional_slash_and_case_sensitive_aliases() {
        for value in ["set", "/set", "//set"] {
            assert_eq!(detect(value).unwrap().literals[0], "/set");
        }
        assert_eq!(detect("/we").unwrap().literals[0], "rustedit");
        assert_eq!(detect("/re").unwrap().literals[0], "rustedit");
        assert_eq!(detect("//re").unwrap().literals[0], "/replace");
        assert_eq!(detect("size").unwrap().literals[0], "size");
        assert_eq!(detect("/size").unwrap().literals[0], "/size");
        assert_eq!(detect("//size").unwrap().literals[0], "/size");
        assert!(detect("flood").is_none());
        assert!(detect("WE").is_none());
        assert!(detect("///set").is_none());
    }

    #[test]
    fn generated_help_only_lists_retained_paths() {
        for path in [
            "/fast",
            "/reorder",
            "none",
            "selwand",
            "navwand",
            "info",
            "tree",
            "repl",
            "cycler",
            "floodfill",
            "deltree",
            "farwand",
            "lrbuild",
            "worldedit",
        ] {
            assert!(entry(path).is_none(), "{path}");
        }
        assert!(
            entries::ENTRIES
                .iter()
                .all(|doc| !doc.footer.contains("This command is deprecated."))
        );
        for path in [
            "rustedit",
            "rustedit help",
            "rustedit trace",
            "tool floodfill",
            "tool tree",
            "/perf",
            "/calculate",
        ] {
            assert!(entry(path).is_some(), "{path}");
        }
    }
}
