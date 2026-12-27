// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! PrintCommandHelp, CommandListBox and the Piston command usage view.
//! Descriptions come from the pinned source. Only registered handlers are listed.
mod entries;

use super::{
    Arguments, Call, Handler, Spec,
    arguments::integer,
    catalog,
    feedback::{GOLD, GRAY, RED, rich, span, usage_parts},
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

// These two global tool routes retain distinct literals so each
// deprecation warning recommends the spelling the player entered.
// In the Piston help tree they share one canonical command.
fn canonical(name: &str) -> &str {
    if name == "flood" { "floodfill" } else { name }
}

fn detect(input: &str) -> Option<&'static Spec> {
    lookup(canonical(input)).or_else(|| match input.strip_prefix('/') {
        Some(less) => lookup(canonical(less)),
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

fn list(call: &mut Call, root: &str, page: i32, parent: &str, commands: &[Spec]) -> Result<()> {
    let mut visible = Vec::new();
    for command in commands {
        if canonical(command.literals[0]) == command.literals[0]
            && command.permitted(call.source)?
        {
            visible.push(command.literals[0]);
        }
    }
    visible.sort_by_key(|name| name.trim_start_matches('/'));
    let window = Page::help(page, visible.len(), call.is_player)?;
    let mut navigation = format!("{root} -s -p %page%");
    let title = if parent.is_empty() {
        String::from("Help")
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
                rich(if parent.is_empty() { invocation } else { name }, GOLD)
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
            Some(RED) | None => GRAY,
            Some(c) => c,
        };
        out.push(rich(word.text, color));
    }
}

fn body(command: &Spec, key: &str) -> Vec<RichSpan<'static>> {
    let Some(doc) = entry(key) else {
        return Vec::new();
    };
    let mut out = vec![
        rich(doc.summary, GRAY),
        rich("\nUsage: ", GRAY),
        rich("/", GOLD),
    ];
    for (i, word) in doc.path.split(' ').enumerate() {
        if i > 0 {
            out.push(rich(" ", GRAY));
        }
        out.push(rich(word, GOLD));
    }
    if !command.usage.is_empty() {
        out.push(rich(" ", GRAY));
        syntax(&mut out, command.usage);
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
                out.push(rich(label, GOLD));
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
        const MARKER: &str = "This command is deprecated.";
        if let Some(rest) = doc.footer.strip_prefix(MARKER)
            && let Some((reason, suggestion)) = rest.split_once("\nPlease use ")
            && let Some(replacement) = suggestion.strip_suffix(" instead.")
        {
            out.extend([
                rich(MARKER, GRAY),
                rich(reason, GRAY),
                rich("\n", GRAY),
                rich("Please use ", GOLD),
                rich(replacement, GOLD)
                    .underlined()
                    .click(Click::Suggest(replacement)),
                rich(" instead.", GOLD),
            ]);
        } else {
            out.push(rich(doc.footer, GRAY));
        }
    }
    out
}

fn usage(call: &mut Call, root: &str, command: &Spec, key: &str, name: &str) -> Result<()> {
    let title = format!("Help for {name}");
    let list = format!("{root} -s {name}");
    let mut out: Vec<RichSpan<'_>> = body(command, key);
    if matches!(command.handler, Handler::Group(_)) {
        out.extend([
            RichSpan::new("\n"),
            rich("> ", GRAY),
            rich("List Subcommands", GOLD)
                .italic()
                .click(Click::Run(&list))
                .hover("List all subcommands of this command", None),
        ]);
    }
    Page::help(1, 1, true)?.reply(call, &title, "", std::iter::once(out))
}

pub(super) fn show(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let root = if call.child_command {
        "/worldedit help"
    } else {
        "//help"
    };
    let page = args
        .option('p')
        .map(|raw| integer(raw, "[-p <page>]"))
        .transpose()?
        .unwrap_or(1);
    let Some(first) = args.next() else {
        return list(call, root, page, "", catalog::COMMANDS);
    };
    let Some(mut current) = detect(first) else {
        call.source.reply_styled(&[
            span("The command '", RED),
            span(first, RED),
            span("' could not be found.", RED),
        ])?;
        return Ok(());
    };
    let mut key = current.literals[0].to_owned();
    while let Some(name) = args.next() {
        let parent = format!("/{key}");
        let Handler::Group(children) = current.handler else {
            call.source.reply_styled(&[
                span("'", RED),
                span(&parent, RED),
                span("' has no sub-commands. (Maybe '", RED),
                span(name, RED),
                span("' is for a parameter?)", RED),
            ])?;
            // The upstream error branch omits the leading slash from the title.
            return usage(call, root, current, &key, &key);
        };
        let Some(child) = children.iter().find(|child| child.literals[0] == name) else {
            call.source.reply_styled(&[
                span("The sub-command '", RED),
                span(name, RED),
                span("' under '", RED),
                span(&parent, RED),
                span("' could not be found.", RED),
            ])?;
            return list(call, root, page, &key, children);
        };
        current = child;
        key = path(&key, name);
    }
    if args.flag('s')
        && let Handler::Group(children) = current.handler
    {
        return list(call, root, page, &key, children);
    }
    usage(call, root, current, &key, &format!("/{key}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registered_path_has_one_source_description() {
        assert!(entries::ENTRIES.windows(2).all(|p| p[0].path < p[1].path));
        fn check(parent: &str, specs: &[Spec]) {
            for command in specs {
                let key = path(parent, canonical(command.literals[0]));
                assert!(entry(&key).is_some(), "{key}");
                if let Handler::Group(children) = command.handler {
                    check(&key, children);
                }
            }
        }
        check("", catalog::COMMANDS);
    }

    #[test]
    fn one_optional_slash_and_case_sensitive_aliases() {
        for value in ["set", "/set", "//set"] {
            assert_eq!(detect(value).unwrap().literals[0], "/set");
        }
        assert_eq!(detect("/we").unwrap().literals[0], "worldedit");
        assert_eq!(detect("flood").unwrap().literals[0], "floodfill");
        assert!(detect("WE").is_none());
        assert!(detect("///set").is_none());
    }
}
