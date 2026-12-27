//! Validate only classes implied by selected event registrations. A ZIP with
//! valid checksums can still contain a stale adapter from an earlier build.
use super::{Plan, filters, hooks};
use anyhow::{Context, Result, ensure};
use cafebabe::{MethodAccessFlags as Method, ParseOptions};
use fabric_codegen::filters::{Atom, Predicate};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
};
use zip::ZipArchive;

// A Java widening conversion (e.g. a method taking Object) could compile
// without the exact declared predicate. Check both fresh and reused classes.
pub(super) fn server_guards<'a>(
    plan: &Plan,
    mut load: impl FnMut(&str) -> Result<Cow<'a, [u8]>>,
) -> Result<()> {
    let mut classes = BTreeMap::<_, BTreeSet<_>>::new();
    for filter in plan.filters.values().flatten() {
        if let Predicate::Test(Atom::ServerGuard(guard)) = &filter.predicate {
            classes
                .entry(guard.class())
                .or_default()
                .insert(guard.method());
        }
    }
    for (owner, methods) in classes {
        let name = owner.replace('.', "/");
        let bytes = load(&format!("{name}.class")).with_context(|| {
            format!("package the server tick predicate class {owner} in the mod")
        })?;
        let class = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )
        .with_context(|| format!("invalid server tick predicate class {owner}"))?;
        ensure!(
            *class.this_class == name,
            "wrong server tick predicate class {owner}"
        );
        for method in methods {
            ensure!(
                hooks::public_static(&class, method, "(Lnet/minecraft/server/MinecraftServer;)Z"),
                "expected a public static boolean {owner}.{method}(MinecraftServer)"
            );
        }
    }
    Ok(())
}

pub(super) fn inspect(archive: &mut ZipArchive<File>, prefix: &str, plan: &Plan) -> Result<()> {
    server_guards(plan, |name| {
        let mut bytes = Vec::new();
        archive.by_name(name)?.read_to_end(&mut bytes)?;
        Ok(Cow::Owned(bytes))
    })?;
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
            if !filters::routed_tick(&plan.filters[&event.id]) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use fabric_codegen::usage::{Mode, Selection};

    #[test]
    fn only_selected_predicate_owners_need_mod_bytecode() -> Result<()> {
        let select = |suffix: &str| {
            Selection::new(Mode::Selected, [format!("filter.63.{suffix}")].into()).plan()
        };
        server_guards(&select("ready")?, |_| panic!("unnecessary class lookup"))?;
        let plan = select("guard_org/demo/Clock#due")?;
        let missing = server_guards(&plan, |name| {
            assert_eq!(name, "org/demo/Clock.class");
            anyhow::bail!("missing")
        })
        .unwrap_err();
        assert!(missing.to_string().contains("org.demo.Clock"));
        assert!(server_guards(&plan, |_| Ok(Cow::Borrowed(b"invalid"))).is_err());
        Ok(())
    }
}
