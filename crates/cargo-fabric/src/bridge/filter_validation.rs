//! Validate only classes implied by selected event registrations. A ZIP with
//! valid checksums can still contain a stale adapter from an earlier build.
use super::{Plan, filters};
use anyhow::{Context, Result, ensure};
use cafebabe::{MethodAccessFlags as Method, ParseOptions};
use std::{collections::BTreeMap, fs::File, io::Read};
use zip::ZipArchive;

pub(super) fn inspect(archive: &mut ZipArchive<File>, prefix: &str, plan: &Plan) -> Result<()> {
    let root = format!("{prefix}/NativeBridge$");
    let mut required = BTreeMap::new();
    if !plan.filters.is_empty() {
        required.insert("Registrations".to_owned(), None);
    }
    if filters::uses_routes(plan) {
        for helper in ["Routes", "Routes$Mask", "Routes$Plan"] {
            required.insert(helper.to_owned(), None);
        }
    }
    if plan.held_interactions() {
        for helper in ["Held", "Held$Rule", "Routes$Mask$Gate"] {
            required.insert(helper.to_owned(), None);
        }
    }
    if plan.scoped_ticks() {
        required.insert("Session".to_owned(), None);
        required.insert("Session$Slot".to_owned(), None);
    }
    if filters::uses_contexts(plan) {
        for helper in ["TickContexts", "TickContexts$Entry"] {
            required.insert(helper.to_owned(), None);
        }
    }
    if plan.filtered_ticks() {
        for event in &plan.events {
            if !plan.filters.contains_key(&event.id)
                || fabric_codegen::filters::supports_interaction(event)
            {
                continue;
            }
            let side = if event.client { "Client" } else { "Server" };
            let name = format!("{side}Adapters$Tick{}", event.id);
            let source = filters::tick_source(event).replace('.', "/");
            if !filters::ready_only(&plan.filters[&event.id]) {
                required.insert(format!("{name}$Scratch"), None);
            }
            required.insert(name, Some(format!("(L{source};)V")));
        }
    }
    for name in archive.file_names() {
        let name = name?;
        if let Some(helper) = name
            .strip_prefix(&root)
            .and_then(|s| s.strip_suffix(".class"))
            && (matches!(
                helper,
                "Registrations"
                    | "TickContexts"
                    | "TickContexts$Entry"
                    | "Session"
                    | "Session$Slot"
                    | "Held"
                    | "Held$Rule"
                    | "Routes"
            ) || helper.starts_with("Routes$")
                || helper.starts_with("Interactions$")
                || helper.starts_with("ClientAdapters$Tick")
                || helper.starts_with("ServerAdapters$Tick"))
        {
            ensure!(
                required.contains_key(helper),
                "unexpected event helper {name}"
            );
        }
    }

    let mut bytes = Vec::new();
    for (helper, descriptor) in required {
        bytes.clear();
        let name = format!("{root}{helper}");
        archive
            .by_name(&format!("{name}.class"))
            .with_context(|| format!("missing event helper {name}"))?
            .read_to_end(&mut bytes)?;
        let class = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )
        .with_context(|| format!("invalid event helper {name}"))?;
        ensure!(*class.this_class == name, "wrong event helper class {name}");
        if helper == "Session" {
            let current = format!("(Ljava/lang/Object;Ljava/lang/Object;)L{name};");
            for (method, signature) in [
                ("current", current.as_str()),
                ("retire", "(Ljava/lang/Object;Ljava/lang/Object;)J"),
            ] {
                ensure!(
                    class.methods.iter().any(|m| {
                        *m.name == *method
                            && m.descriptor.to_string() == signature
                            && m.access_flags.contains(Method::STATIC)
                            && !m.access_flags.contains(Method::NATIVE)
                    }),
                    "incorrect session adapter {name}.{method}{signature}"
                );
            }
        }
        if let Some(descriptor) = descriptor {
            for (method, signature) in [("install", "()V"), ("accept", descriptor.as_str())] {
                ensure!(
                    class.methods.iter().any(|m| {
                        *m.name == *method
                            && m.descriptor.to_string() == signature
                            && m.access_flags.contains(Method::STATIC)
                            && !m.access_flags.contains(Method::NATIVE)
                    }),
                    "incorrect tick adapter {name}.{method}{signature}"
                );
            }
        }
    }
    Ok(())
}
