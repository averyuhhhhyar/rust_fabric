//! A versioned inventory of public JVM declarations. Count a direct binding
//! only when its owner, name and complete erased descriptor agree.
use super::{EVENT, Scope, match_adapters, match_catalog, read_bundle, registration_method};
use crate::tools::Tools;
use anyhow::{Context, Result, ensure};
use cafebabe::{
    ClassAccessFlags as Class, ClassFile, FieldAccessFlags as Field, MethodAccessFlags as Method,
    attributes::{AttributeData, AttributeInfo},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, Write},
};

mod routes;

const API: &str = "net.fabricmc.fabric.api.";
type Inventory = BTreeMap<String, BTreeMap<String, Declarations>>;

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Annotation,
    Enum,
    Interface,
    Record,
    Class,
}

#[derive(Serialize)]
pub(super) struct Declarations {
    kind: Kind,
    access: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    enclosing: Option<String>,
    superclass: Option<String>,
    interfaces: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signature: Option<String>,
    members: Vec<Member>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum MemberKind {
    Field,
    Constructor,
    Method,
}

#[derive(Serialize)]
struct Member {
    kind: MemberKind,
    name: String,
    descriptor: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    signature: Option<String>,
    access: u16,
    is_static: bool,
    synthetic: bool,
    bridge: bool,
    bindings: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    callback_for: BTreeSet<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    adapter: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rust_operation: Option<&'static str>,
}

fn signature(attributes: &[AttributeInfo<'_>]) -> Option<String> {
    attributes
        .iter()
        .find_map(|attribute| match &attribute.data {
            AttributeData::Signature(value) => Some(value.to_string()),
            _ => None,
        })
}

impl Declarations {
    pub(super) fn read(info: &ClassFile<'_>, enclosing: Option<String>) -> Self {
        let access = &info.access_flags;
        let kind = if access.contains(Class::ANNOTATION) {
            Kind::Annotation
        } else if access.contains(Class::ENUM) {
            Kind::Enum
        } else if access.contains(Class::INTERFACE) {
            Kind::Interface
        } else if info
            .attributes
            .iter()
            .any(|attribute| matches!(attribute.data, AttributeData::Record(_)))
        {
            Kind::Record
        } else {
            Kind::Class
        };
        let fields = info
            .fields
            .iter()
            .filter(|field| field.access_flags.contains(Field::PUBLIC))
            .map(|field| Member {
                kind: MemberKind::Field,
                name: field.name.to_string(),
                descriptor: field.descriptor.to_string(),
                signature: signature(&field.attributes),
                access: field.access_flags.bits(),
                is_static: field.access_flags.contains(Field::STATIC),
                synthetic: field.access_flags.contains(Field::SYNTHETIC),
                bridge: false,
                bindings: BTreeSet::new(),
                callback_for: BTreeSet::new(),
                adapter: None,
                rust_operation: None,
            });
        let methods = info
            .methods
            .iter()
            .filter(|method| method.access_flags.contains(Method::PUBLIC))
            .map(|method| Member {
                kind: if method.name == "<init>" {
                    MemberKind::Constructor
                } else {
                    MemberKind::Method
                },
                name: method.name.to_string(),
                descriptor: method.descriptor.to_string(),
                signature: signature(&method.attributes),
                access: method.access_flags.bits(),
                is_static: method.access_flags.contains(Method::STATIC),
                synthetic: method.access_flags.contains(Method::SYNTHETIC),
                bridge: method.access_flags.contains(Method::BRIDGE),
                bindings: BTreeSet::new(),
                callback_for: BTreeSet::new(),
                adapter: None,
                rust_operation: None,
            });
        let mut members: Vec<_> = fields.chain(methods).collect();
        members.sort_unstable_by(|a, b| {
            (a.kind, &a.name, &a.descriptor).cmp(&(b.kind, &b.name, &b.descriptor))
        });
        Self {
            kind,
            access: access.bits(),
            enclosing,
            superclass: info.super_class.as_ref().map(|name| name.replace('/', ".")),
            interfaces: info
                .interfaces
                .iter()
                .map(|name| name.replace('/', "."))
                .collect(),
            signature: signature(&info.attributes),
            members,
        }
    }
}

/// The same member can be reached through more than one Rust view. Retain
/// every binding key but count the JVM declaration only once.
fn bind(
    owners: &mut BTreeMap<&str, &mut Declarations>,
    owner: &str,
    name: &str,
    descriptor: &str,
    key: String,
) -> Result<()> {
    let declarations = owners
        .get_mut(owner)
        .with_context(|| format!("generated binding {key} has no public Fabric owner {owner}"))?;
    let mut candidates = declarations
        .members
        .iter_mut()
        .filter(|m| m.name == name && m.descriptor == descriptor);
    let member = candidates.next().with_context(|| {
        format!("generated binding {key} has no declaration {owner}.{name} {descriptor}")
    })?;
    ensure!(
        candidates.next().is_none(),
        "duplicate declaration {owner}.{name} {descriptor}"
    );
    if key.starts_with("tag.") {
        ensure!(
            member.kind == MemberKind::Field
                && member.is_static
                && member.access & Field::FINAL.bits() != 0,
            "expected public static final tag {owner}.{name} {descriptor}"
        );
    }
    ensure!(
        member.bindings.insert(key),
        "duplicate binding for {owner}.{name} {descriptor}"
    );
    Ok(())
}

// These typed facades can return an owned snapshot, defer registration or
// compute a value entirely in Rust. Keep the direct-binding count unchanged.
fn match_operation(
    inventory: &mut Inventory,
    operation: &fabric_codegen::RustOperation,
) -> Result<()> {
    let owner = operation.owner;
    let name = operation.name;
    let descriptor = operation.descriptor;
    let declarations = inventory
        .get_mut(operation.module)
        .and_then(|owners| owners.get_mut(owner))
        .with_context(|| {
            format!(
                "missing {owner} in {} for {}",
                operation.module, operation.key
            )
        })?;
    let mut matches = declarations
        .members
        .iter_mut()
        .filter(|member| member.name == name && member.descriptor == descriptor);
    let member = matches
        .next()
        .with_context(|| format!("missing {owner}.{name} {descriptor} for {}", operation.key))?;
    ensure!(
        matches.next().is_none(),
        "duplicate declaration {owner}.{name} {descriptor}"
    );
    let kind = if descriptor.starts_with('(') {
        MemberKind::Method
    } else {
        MemberKind::Field
    };
    ensure!(
        member.is_static == operation.is_static && member.kind == kind,
        "wrong receiver or member kind for {owner}.{name} {descriptor}"
    );
    ensure!(
        !member.synthetic && !member.bridge,
        "synthetic target for {}",
        operation.key
    );
    ensure!(
        member.rust_operation.is_none(),
        "duplicate Rust operation for {owner}.{name} {descriptor}"
    );
    member.rust_operation = Some(operation.key);
    Ok(())
}

fn inventory(tools: &Tools) -> Result<(String, Inventory)> {
    let (version, mut modules) = read_bundle(File::open(tools.fabric_bundle()?)?, Scope::Public)?;
    let events = fabric_codegen::events();
    match_catalog(&mut modules, &events)?;
    match_adapters(&mut modules, fabric_codegen::EVENT_ADAPTERS)?;
    let mut inventory = Inventory::new();
    for (module, classes) in modules {
        let out = inventory.entry(module).or_default();
        for (owner, surface) in classes {
            let mut declarations = surface
                .declarations
                .context("missing public declarations")?;
            if !surface.adapter_methods.is_empty() {
                for member in &mut declarations.members {
                    if member.kind == MemberKind::Method {
                        let key = format!("{}{}", member.name, member.descriptor);
                        member.adapter = surface.adapter_methods.get(&key).copied();
                    }
                }
            }
            out.insert(owner, declarations);
        }
    }
    for operation in fabric_codegen::RUST_OPERATIONS {
        match_operation(&mut inventory, operation)?;
    }
    let mut owners = BTreeMap::new();
    for classes in inventory.values_mut() {
        for (owner, declarations) in classes {
            ensure!(
                owners.insert(owner.as_str(), declarations).is_none(),
                "duplicate Fabric owner {owner}"
            );
        }
    }
    for event in events {
        for owner in event.owners() {
            let (name, descriptor) = registration_method(&event)
                .map_or((event.name.as_str(), EVENT), |(name, descriptor, _)| {
                    (name, descriptor)
                });
            bind(&mut owners, owner, name, descriptor, event.key())?;
        }
    }
    for entry in fabric_codegen::projected_members() {
        if entry.owner.starts_with(API) {
            bind(
                &mut owners,
                &entry.owner,
                &entry.name,
                &entry.descriptor,
                entry.key,
            )?;
        }
    }
    routes::link_callbacks(&mut owners)?;
    // Use the same closed set of translatable static methods as packaging.
    // Some Fabric bodies call other pinned inputs, so a module-only scan
    // would give different answers.
    for method in crate::coverage::catalog(tools)?.methods {
        if method.owner.starts_with(API)
            && let Some(path) = method.rust
        {
            bind(
                &mut owners,
                &method.owner,
                &method.name,
                &method.descriptor,
                format!("static.{path}"),
            )?;
        }
    }
    Ok((version, inventory))
}

#[derive(Default, Serialize)]
struct Totals {
    classes: usize,
    fields: usize,
    constructors: usize,
    methods: usize,
    synthetic: usize,
    bridges: usize,
    bound: usize,
}

impl Totals {
    fn from_types<'a>(types: impl Iterator<Item = &'a Declarations>) -> Self {
        let mut result = Self::default();
        for class in types {
            result.classes += 1;
            for member in &class.members {
                match member.kind {
                    MemberKind::Field => result.fields += 1,
                    MemberKind::Constructor => result.constructors += 1,
                    MemberKind::Method => result.methods += 1,
                }
                result.bound += usize::from(!member.bindings.is_empty());
                result.synthetic += usize::from(member.synthetic);
                result.bridges += usize::from(member.bridge);
            }
        }
        result
    }
    fn row(&self, name: &str, out: &mut impl Write) -> io::Result<()> {
        writeln!(
            out,
            "{name:43} {:5} {:6} {:5} {:7} {:5}",
            self.classes, self.fields, self.constructors, self.methods, self.bound
        )
    }
}

pub(crate) fn report(tools: &Tools, json: bool, gaps: bool) -> Result<()> {
    let (version, modules) = inventory(tools)?;
    let summary = Totals::from_types(modules.values().flat_map(|types| types.values()));
    let mut out = io::BufWriter::new(io::stdout().lock());
    if gaps {
        return routes::report(&version, &modules, json, out);
    }
    if json {
        #[derive(Serialize)]
        struct Report {
            version: String,
            summary: Totals,
            modules: Inventory,
        }
        serde_json::to_writer_pretty(
            &mut out,
            &Report {
                version,
                summary,
                modules,
            },
        )?;
        writeln!(out)?;
    } else {
        writeln!(out, "Fabric API {version}     Public JVM declarations")?;
        writeln!(out, "{:<43} Types Fields Ctors Methods Bound", "Module")?;
        for (module, classes) in &modules {
            Totals::from_types(classes.values()).row(module, &mut out)?;
        }
        summary.row("Total", &mut out)?;
        writeln!(
            out,
            "Bound counts declarations with a generated event, tag constant, view member or translated static method."
        )?;
        writeln!(
            out,
            "Use --json for exact signatures, binding keys, event adapters and {} typed Rust operations. Runtime behavior requires separate tests.",
            fabric_codegen::RUST_OPERATIONS.len()
        )?;
    }
    Ok(out.flush()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    pub(super) fn method(descriptor: &str) -> Member {
        Member {
            kind: MemberKind::Method,
            name: "place".into(),
            descriptor: descriptor.into(),
            signature: None,
            access: Method::PUBLIC.bits(),
            is_static: false,
            synthetic: false,
            bridge: false,
            bindings: BTreeSet::new(),
            callback_for: BTreeSet::new(),
            adapter: None,
            rust_operation: None,
        }
    }

    pub(super) fn with_methods(members: Vec<Member>) -> Declarations {
        Declarations {
            kind: Kind::Class,
            access: Class::PUBLIC.bits(),
            superclass: None,
            enclosing: None,
            signature: None,
            interfaces: Vec::new(),
            members,
        }
    }

    #[test]
    fn typed_operations_require_the_module_receiver_and_real_declaration() -> Result<()> {
        let operation = fabric_codegen::RustOperation {
            module: "fabric-api-base",
            owner: "Probe",
            name: "place",
            descriptor: "(I)V",
            is_static: false,
            key: "rust.place",
            rust: "Probe::place",
        };
        let mut inventory = Inventory::new();
        assert!(match_operation(&mut inventory, &operation).is_err());
        inventory
            .entry(operation.module.into())
            .or_default()
            .insert(
                operation.owner.into(),
                with_methods(vec![method("(J)V"), method("(I)V")]),
            );
        for wrong in [
            fabric_codegen::RustOperation {
                module: "wrong",
                ..operation
            },
            fabric_codegen::RustOperation {
                is_static: true,
                ..operation
            },
            fabric_codegen::RustOperation {
                descriptor: "(I)Z",
                ..operation
            },
        ] {
            assert!(match_operation(&mut inventory, &wrong).is_err());
        }
        match_operation(&mut inventory, &operation)?;
        assert!(match_operation(&mut inventory, &operation).is_err());
        let class = &inventory[operation.module][operation.owner];
        assert!(class.members[0].rust_operation.is_none());
        assert_eq!(class.members[1].rust_operation, Some("rust.place"));
        assert_eq!(Totals::from_types([class].into_iter()).bound, 0);
        Ok(())
    }

    #[test]
    fn overloads_and_aliases_count_the_exact_declaration_once() -> Result<()> {
        let mut block = with_methods(vec![method("(I)V"), method("(J)V"), method("(I)I")]);
        let mut owners = BTreeMap::from([("Block", &mut block)]);
        for alias in ["method.Block.place", "method.Frame.place"] {
            bind(&mut owners, "Block", "place", "(I)V", alias.to_owned())?;
        }
        assert!(
            bind(
                &mut owners,
                "Block",
                "place",
                "(I)V",
                "method.Block.place".into()
            )
            .is_err()
        );
        assert!(bind(&mut owners, "Item", "place", "(I)V", "wrong".into()).is_err());
        assert!(bind(&mut owners, "Block", "place", "(I)J", "wrong".into()).is_err());
        let counts = Totals::from_types([&block].into_iter());
        assert_eq!((counts.methods, counts.bound), (3, 1));
        assert_eq!(block.members[0].bindings.len(), 2);
        assert!(block.members[1..].iter().all(|m| m.bindings.is_empty()));
        Ok(())
    }

    #[test]
    fn convention_keys_reject_instance_or_mutable_fields() -> Result<()> {
        let mut field = method("Lnet/minecraft/tags/TagKey;");
        field.kind = MemberKind::Field;
        field.name = "ORES".into();
        let mut tags = with_methods(vec![field]);
        let bind_tag = |tags: &mut Declarations| {
            let field = &tags.members[0];
            let name = field.name.clone();
            let descriptor = field.descriptor.clone();
            let mut owners = BTreeMap::from([("Tags", tags)]);
            bind(
                &mut owners,
                "Tags",
                &name,
                &descriptor,
                "tag.Tags.ORES".into(),
            )
        };
        tags.members[0].is_static = false;
        tags.members[0].access = Field::FINAL.bits();
        assert!(bind_tag(&mut tags).is_err());
        tags.members[0].is_static = true;
        tags.members[0].access = 0;
        assert!(bind_tag(&mut tags).is_err());
        tags.members[0].access = Field::FINAL.bits();
        bind_tag(&mut tags)?;
        Ok(())
    }

    #[test]
    fn ambiguous_bytecode_and_conflicting_scopes_are_rejected() {
        for args in [
            vec!["cargo-fabric", "coverage", "--gaps"],
            vec!["cargo-fabric", "coverage", "--gaps", "--events"],
        ] {
            assert!(crate::Cli::try_parse_from(args).is_err());
        }
        assert!(
            crate::Cli::try_parse_from([
                "cargo-fabric",
                "coverage",
                "--fabric",
                "--gaps",
                "--json"
            ])
            .is_ok()
        );
        let mut invalid = with_methods(vec![method("()V"), method("()V")]);
        let mut owners = BTreeMap::from([("Block", &mut invalid)]);
        assert!(
            bind(
                &mut owners,
                "Block",
                "place",
                "()V",
                "duplicated".to_owned()
            )
            .is_err()
        );
        assert!(
            crate::Cli::try_parse_from(["cargo-fabric", "coverage", "--fabric", "--events"])
                .is_err()
        );
        assert!(
            crate::Cli::try_parse_from([
                "cargo-fabric",
                "--offline",
                "coverage",
                "--fabric",
                "--json"
            ])
            .is_ok()
        );
    }

    #[test]
    #[ignore = "requires the pinned Fabric API, game and loader in the managed cache"]
    fn pinned_fabric_api_counts_include_synthetic_and_nested_members() -> Result<()> {
        let (version, modules) = inventory(&Tools::new(true)?)?;
        assert_eq!(version, "0.170.1+26.4.1");
        assert_eq!(modules.len(), 45);
        let counts = Totals::from_types(modules.values().flat_map(|m| m.values()));
        assert_eq!(
            (
                counts.classes,
                counts.fields,
                counts.constructors,
                counts.methods
            ),
            (713, 1100, 52, 2116)
        );
        assert_eq!(counts.synthetic, 82);
        let members = || {
            modules
                .values()
                .flat_map(|m| m.values())
                .flat_map(|c| &c.members)
        };
        assert_eq!(
            members()
                .filter(|m| m.bindings.iter().any(|b| b.starts_with("event.")))
                .count(),
            fabric_codegen::events()
                .iter()
                .map(|event| event.owners().count())
                .sum::<usize>()
        );
        let operations: BTreeSet<_> = members().filter_map(|m| m.rust_operation).collect();
        assert_eq!(operations.len(), fabric_codegen::RUST_OPERATIONS.len());
        assert!(
            modules["fabric-mod-protocol-api-v1"]
                .values()
                .flat_map(|owner| &owner.members)
                .all(|m| m.rust_operation.is_some())
        );
        let callbacks = members()
            .filter(|m| !m.callback_for.is_empty())
            .collect::<Vec<_>>();
        assert_eq!(callbacks.len(), 231);
        assert_eq!(
            callbacks
                .iter()
                .map(|m| m.callback_for.len())
                .sum::<usize>(),
            233
        );
        assert!(
            callbacks
                .iter()
                .all(|m| m.kind == MemberKind::Method && m.bindings.is_empty() && !m.is_static)
        );
        let mut report = Vec::new();
        routes::report(&version, &modules, true, &mut report)?;
        let parsed: serde_json::Value = serde_json::from_slice(&report)?;
        let candidates = parsed["candidates"].as_array().unwrap();
        assert_eq!(
            candidates.len()
                + counts.bound
                + counts.synthetic
                + callbacks.len()
                + operations.len()
                + 11,
            counts.fields + counts.constructors + counts.methods
        );
        assert!(candidates.iter().all(
            |c| c.get("callback_for").is_none() && c["bindings"].as_array().unwrap().is_empty()
        ));
        assert!(
            candidates
                .iter()
                .any(|c| c["owner"] == "net.fabricmc.fabric.api.util.TriState"
                    && c["name"] == "CODEC"
                    && c["need"] == "static_field")
        );
        let adapted: Vec<_> = members().filter(|m| m.adapter.is_some()).collect();
        assert_eq!(adapted.len(), 11);
        assert!(
            adapted
                .iter()
                .all(|m| m.bindings.is_empty() && m.kind == MemberKind::Method)
        );
        assert_eq!(adapted.iter().filter(|m| m.name == "create").count(), 3);
        assert_eq!(adapted.iter().filter(|m| !m.is_static).count(), 1);
        let tags = &modules["fabric-convention-tags-v2"];
        let counts = Totals::from_types(tags.values());
        assert_eq!(counts.bound, 662);
        assert_eq!(
            tags.values()
                .filter(|t| t.members.iter().any(|m| !m.bindings.is_empty()))
                .count(),
            9
        );
        let packet = &modules["fabric-networking-api-v1"]["net.fabricmc.fabric.api.networking.v1.PacketSender"];
        assert!(packet.members.iter().any(|m| m.name == "disconnect"
            && m.descriptor == "(Lnet/minecraft/network/chat/Component;)V"
            && m.bindings.contains("method.PacketSender.disconnect")));
        assert!(members().any(|m| m.name == "isProfilingEnabled"
            && m.bindings.iter().any(|b| b.starts_with("static."))));
        assert!(
            members()
                .any(|m| m.signature.is_some() && m.descriptor == EVENT && !m.bindings.is_empty())
        );
        Ok(())
    }
}
