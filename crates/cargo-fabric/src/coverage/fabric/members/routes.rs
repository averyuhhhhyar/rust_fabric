//! Distinguish a missing call surface from the callback method a Rust
//! listener already implements. Signatures come from the same pinned class
//! files as the public member inventory.
use super::{API, Declarations, Field, Inventory, Kind, Member, MemberKind, Method};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
};

/// All supported subscriptions currently return a concrete Event<Listener>
/// or are fields of that type. Fail closed on type parameters, wildcards and
/// nested generics rather than attributing them to an unrelated overload.
fn listener(member: &Member) -> Result<String> {
    let signature = member
        .signature
        .as_deref()
        .context("missing generic event signature")?;
    let signature = match member.kind {
        MemberKind::Field => signature,
        MemberKind::Method => {
            signature
                .split_once(')')
                .context("event method has no return type")?
                .1
        }
        MemberKind::Constructor => anyhow::bail!("constructor cannot supply an event"),
    };
    let owner = signature
        .strip_prefix("Lnet/fabricmc/fabric/api/event/Event<L")
        .and_then(|v| v.strip_suffix(";>;"))
        .context("expected Event<Listener>")?;
    ensure!(
        !owner.is_empty() && !owner.contains([';', '<', '>', '.', '[']),
        "unsupported listener {owner}"
    );
    Ok(owner.replace('/', "."))
}

fn callback(class: &mut Declarations) -> Result<&mut Member> {
    ensure!(
        matches!(class.kind, Kind::Interface) && class.interfaces.is_empty(),
        "expected a direct Fabric listener interface"
    );
    let mut abstract_methods = class.members.iter_mut().filter(|m| {
        m.kind == MemberKind::Method
            && !m.is_static
            && !m.bridge
            && !m.synthetic
            && m.access & Method::ABSTRACT.bits() != 0
    });
    let method = abstract_methods.next().context("missing listener method")?;
    ensure!(
        abstract_methods.next().is_none(),
        "ambiguous listener methods"
    );
    Ok(method)
}

pub(super) fn link_callbacks(owners: &mut BTreeMap<&str, &mut Declarations>) -> Result<()> {
    let mut registrations = BTreeMap::<String, BTreeSet<String>>::new();
    for (owner, class) in owners.iter() {
        for member in &class.members {
            for key in member
                .bindings
                .iter()
                .filter(|key| key.starts_with("event."))
            {
                let target = listener(member)
                    .with_context(|| format!("{owner}.{} for {key}", member.name))?;
                // ServerMessageDecoratorEvent uses Minecraft's ChatDecorator.
                // It has a subscription but no declaration in the Fabric JAR.
                if target == "net.minecraft.network.chat.ChatDecorator" {
                    ensure!(
                        *owner == "net.fabricmc.fabric.api.message.v1.ServerMessageDecoratorEvent"
                            && member.name == "EVENT",
                        "unexpected game listener on {key}"
                    );
                    continue;
                }
                ensure!(
                    target.starts_with(API),
                    "unknown listener API {target} on {key}"
                );
                registrations.entry(target).or_default().insert(key.clone());
            }
        }
    }
    for (owner, keys) in registrations {
        let class = owners
            .get_mut(owner.as_str())
            .with_context(|| format!("missing public listener {owner}"))?;
        callback(class)
            .with_context(|| format!("resolving callback for {owner}"))?
            .callback_for = keys;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum Need {
    EnumConstant,
    StaticField,
    InstanceField,
    Constructor,
    StaticMethod,
    AbstractMethod,
    InstanceMethod,
}

impl Need {
    fn classify(m: &Member) -> Option<Self> {
        if !m.bindings.is_empty()
            || !m.callback_for.is_empty()
            || m.rust_operation.is_some()
            || m.adapter.is_some()
            || m.synthetic
            || m.bridge
        {
            return None;
        }
        Some(match m.kind {
            MemberKind::Field if m.access & Field::ENUM.bits() != 0 => Self::EnumConstant,
            MemberKind::Field if m.is_static => Self::StaticField,
            MemberKind::Field => Self::InstanceField,
            MemberKind::Constructor => Self::Constructor,
            MemberKind::Method if m.is_static => Self::StaticMethod,
            MemberKind::Method if m.access & Method::ABSTRACT.bits() != 0 => Self::AbstractMethod,
            MemberKind::Method => Self::InstanceMethod,
        })
    }
}

#[derive(Serialize)]
struct Candidate<'a> {
    module: &'a str,
    owner: &'a str,
    need: Need,
    #[serde(flatten)]
    declaration: &'a Member,
}

/// An inventory of unclassified declarations, not a compatibility score.
/// A handwritten operation might still cover a row. Keep full descriptors
/// so callers can distinguish overloads and compare successive reports.
#[derive(Serialize)]
struct Gaps<'a> {
    version: &'a str,
    counts: BTreeMap<Need, usize>,
    candidates: Vec<Candidate<'a>>,
}
impl<'a> Gaps<'a> {
    fn collect(version: &'a str, modules: &'a Inventory) -> Self {
        let mut counts = BTreeMap::new();
        let mut candidates = vec![];
        for (module, classes) in modules {
            for (owner, class) in classes {
                for declaration in &class.members {
                    if let Some(need) = Need::classify(declaration) {
                        *counts.entry(need).or_default() += 1;
                        candidates.push(Candidate {
                            module,
                            owner,
                            need,
                            declaration,
                        });
                    }
                }
            }
        }
        Self {
            version,
            counts,
            candidates,
        }
    }
}

pub(super) fn report(
    version: &str,
    modules: &Inventory,
    json: bool,
    mut out: impl Write,
) -> Result<()> {
    let gaps = Gaps::collect(version, modules);
    if json {
        serde_json::to_writer_pretty(&mut out, &gaps)?;
    } else {
        for candidate in &gaps.candidates {
            let member = candidate.declaration;
            writeln!(
                out,
                "{} {:?} {}.{} {}",
                candidate.module, candidate.need, candidate.owner, member.name, member.descriptor
            )?;
        }
        writeln!(
            out,
            "Fabric {version} has {} declarations without an indexed route. Check higher-level Rust operations before adding bindings.",
            gaps.candidates.len()
        )?;
    }
    Ok(out.flush()?)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{method, with_methods};
    use super::*;

    #[test]
    fn concrete_generic_interface_is_required() -> Result<()> {
        let mut event = method("()Lnet/fabricmc/fabric/api/event/Event;");
        event.signature = Some(
            "(Lgame/Entity;)Lnet/fabricmc/fabric/api/event/Event<Lexample/Test$Fire;>;".into(),
        );
        assert_eq!(listener(&event)?, "example.Test$Fire");
        for bad in [
            "TT;",
            "Lexample/Other;",
            "Lnet/fabricmc/fabric/api/event/Event<Lexample/Wrong<Ljava/lang/String;>;>;",
            "Lnet/fabricmc/fabric/api/event/Event<+Lexample/One;>;",
        ] {
            event.signature = Some(format!("(){bad}"));
            assert!(listener(&event).is_err());
        }
        Ok(())
    }

    #[test]
    fn aliases_and_default_methods_do_not_create_more_abstract_callbacks() -> Result<()> {
        let mut event = method("()Lnet/fabricmc/fabric/api/event/Event;");
        event.signature = Some(
            "()Lnet/fabricmc/fabric/api/event/Event<Lnet/fabricmc/fabric/api/test/Hit;>;".into(),
        );
        event.bindings.insert("event.Family.AFTER".into());
        event.bindings.insert("event.Family.ALIAS".into());
        let mut methods = with_methods(vec![method("(I)V"), method("(J)V")]);
        methods.kind = Kind::Interface;
        methods.members[0].access |= Method::ABSTRACT.bits();
        let mut factories = with_methods(vec![event]);
        let mut owners = BTreeMap::from([
            ("Family", &mut factories),
            ("net.fabricmc.fabric.api.test.Hit", &mut methods),
        ]);
        link_callbacks(&mut owners)?;
        assert_eq!(methods.members[0].callback_for.len(), 2);
        assert_eq!(Need::classify(&methods.members[0]), None);
        assert_eq!(
            Need::classify(&methods.members[1]),
            Some(Need::InstanceMethod)
        );
        methods.members[1].access |= Method::ABSTRACT.bits();
        assert!(callback(&mut methods).is_err());
        methods.members[1].bridge = true;
        assert!(callback(&mut methods).is_ok());
        assert_eq!(Need::classify(&methods.members[1]), None);
        methods.interfaces.push("example.Parent".into());
        assert!(callback(&mut methods).is_err());
        Ok(())
    }
}
