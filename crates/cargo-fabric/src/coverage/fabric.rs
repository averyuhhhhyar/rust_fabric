//! Compare the generated catalog with Fabric's declared modules. Event-valued
//! methods need a receiver or arguments, so never count them as static fields.
pub(crate) mod members;
use crate::tools::Tools;
use anyhow::{Context, Result, ensure};
use cafebabe::{
    ClassAccessFlags as Class, FieldAccessFlags as Field, MethodAccessFlags as Method,
    ParseOptions,
    attributes::{AttributeData, InnerClassAccessFlags as Inner},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, Cursor, Read, Seek, Write},
};
use zip::ZipArchive;

const EVENT: &str = "Lnet/fabricmc/fabric/api/event/Event;";

#[derive(Deserialize)]
struct Manifest {
    id: String,
    version: String,
    #[serde(default)]
    jars: Vec<NestedJar>,
}

#[derive(Deserialize)]
struct NestedJar {
    file: String,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Receiver {
    Static,
    Instance,
}

#[derive(Default, Serialize)]
struct Surface {
    #[serde(skip_serializing_if = "Option::is_none")]
    enclosing: Option<String>,
    /// The event ID comes from this version's Rust catalog. None denotes a gap.
    fields: BTreeMap<String, Option<i32>>,
    methods: BTreeMap<String, Receiver>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    generated_methods: BTreeMap<String, i32>,
    // The event report stays small and keeps its original JSON schema.
    #[serde(skip)]
    declarations: Option<members::Declarations>,
}

type Classes = BTreeMap<String, Surface>;
type Modules = BTreeMap<String, Classes>;

#[derive(Clone, Copy)]
enum Scope {
    Events,
    Public,
}

fn inspect(bytes: &[u8], classes: &mut Classes, scope: Scope) -> Result<()> {
    let info =
        cafebabe::parse_class_with_options(bytes, ParseOptions::default().parse_bytecode(false))?;
    if !info.access_flags.contains(Class::PUBLIC) {
        return Ok(());
    }
    let owner = info.this_class.replace('/', ".");
    let mut surface = Surface::default();
    for attribute in &info.attributes {
        if let AttributeData::InnerClasses(entries) = &attribute.data
            && let Some(entry) = entries
                .iter()
                .find(|e| *e.inner_class_info == *info.this_class)
        {
            let Some(parent) = &entry.outer_class_info else {
                return Ok(());
            };
            if entry.inner_name.is_none() || !entry.access_flags.contains(Inner::PUBLIC) {
                return Ok(());
            }
            surface.enclosing = Some(parent.replace('/', "."));
        }
    }
    if matches!(scope, Scope::Public) {
        surface.declarations = Some(members::Declarations::read(
            &info,
            surface.enclosing.clone(),
        ));
    }
    for field in info.fields {
        if field.access_flags.contains(Field::PUBLIC | Field::STATIC)
            && field.descriptor.to_string() == EVENT
        {
            surface.fields.insert(field.name.into_owned(), None);
        }
    }
    for method in info.methods {
        if method.access_flags.contains(Method::PUBLIC)
            && method.descriptor.return_type.to_string() == EVENT
        {
            surface.methods.insert(
                format!("{}{}", method.name, method.descriptor),
                if method.access_flags.contains(Method::STATIC) {
                    Receiver::Static
                } else {
                    Receiver::Instance
                },
            );
        }
    }
    ensure!(
        classes.insert(owner, surface).is_none(),
        "duplicate Fabric API class"
    );
    Ok(())
}

fn visible_types(classes: &mut Classes) {
    // A public member class may have a package-private enclosing class.
    // Index the entire JAR first so ZIP entry order has no effect.
    let mut visible = BTreeSet::new();
    for (name, class) in classes.iter() {
        let mut next = class.enclosing.as_ref();
        let mut depth = 0;
        while let Some(parent) = next {
            let Some(enclosing) = classes.get(parent) else {
                break;
            };
            depth += 1;
            if depth > classes.len() {
                break;
            }
            next = enclosing.enclosing.as_ref();
        }
        if next.is_none() {
            visible.insert(name.clone());
        }
    }
    classes.retain(|name, _| visible.contains(name));
}

fn manifest(archive: &mut ZipArchive<impl Read + Seek>) -> Result<Manifest> {
    Ok(serde_json::from_reader(
        archive.by_name("fabric.mod.json")?,
    )?)
}

fn read_bundle(reader: impl Read + Seek, scope: Scope) -> Result<(String, Modules)> {
    let mut bundle = ZipArchive::new(reader)?;
    let root = manifest(&mut bundle)?;
    ensure!(
        root.id == "fabric-api" && !root.jars.is_empty(),
        "expected a Fabric API bundle"
    );
    let mut modules = Modules::new();
    let mut bytes = Vec::new();
    let mut class = Vec::new();
    for jar in root.jars {
        bytes.clear();
        bundle.by_name(&jar.file)?.read_to_end(&mut bytes)?;
        let mut archive = ZipArchive::new(Cursor::new(&bytes))?;
        let id = manifest(&mut archive)?.id;
        let mut classes = Classes::new();
        for index in 0..archive.len() {
            let mut file = archive.by_index(index)?;
            let name = file.name()?;
            if !name.starts_with("net/fabricmc/fabric/api/")
                || !name.ends_with(".class")
                || name.ends_with("/package-info.class")
            {
                continue;
            }
            class.clear();
            file.read_to_end(&mut class)?;
            inspect(&class, &mut classes, scope)
                .with_context(|| format!("reading {id} in {}", jar.file))?;
        }
        visible_types(&mut classes);
        ensure!(
            modules.insert(id, classes).is_none(),
            "duplicate Fabric module in {}",
            jar.file
        );
    }
    Ok((root.version, modules))
}

fn match_catalog(modules: &mut Modules, events: &[fabric_codegen::Event]) -> Result<()> {
    for event in events {
        for owner in event.owners() {
            let class = modules
                .get_mut(&event.module)
                .and_then(|classes| classes.get_mut(owner))
                .with_context(|| format!("missing event owner {owner}"))?;
            if let Some(name) = &event.model_factory {
                let key = format!("{name}{}", fabric_codegen::MODEL_FACTORY_DESCRIPTOR);
                ensure!(
                    matches!(class.methods.get(&key), Some(Receiver::Instance)),
                    "missing model context method {owner}.{key}"
                );
                ensure!(
                    class.generated_methods.insert(key, event.id).is_none(),
                    "duplicate registration for {owner}.{name}"
                );
                continue;
            }
            if let Some(name) = &event.screen_factory {
                let key = format!("{name}{}", fabric_codegen::SCREEN_FACTORY_DESCRIPTOR);
                ensure!(
                    matches!(class.methods.get(&key), Some(Receiver::Static)),
                    "missing static screen factory {owner}.{key}"
                );
                ensure!(
                    class.generated_methods.insert(key, event.id).is_none(),
                    "duplicate registration for {owner}.{name}"
                );
                continue;
            }
            let slot = class.fields.get_mut(&event.name).with_context(|| {
                format!(
                    "catalog field absent from {}: {}.{}",
                    event.module, owner, event.name
                )
            })?;
            ensure!(
                slot.is_none(),
                "duplicate registration for {}.{}",
                owner,
                event.name
            );
            *slot = Some(event.id);
        }
    }
    Ok(())
}

#[derive(Default, Serialize)]
struct Counts {
    top_level: usize,
    nested: usize,
    fields: usize,
    generated: usize,
    event_methods: usize,
    generated_methods: usize,
}

impl Counts {
    fn from_classes<'a>(classes: impl Iterator<Item = &'a Surface>) -> Self {
        let mut counts = Self::default();
        for class in classes {
            if class.enclosing.is_some() {
                counts.nested += 1;
            } else {
                counts.top_level += 1;
            }
            counts.fields += class.fields.len();
            counts.generated += class.fields.values().flatten().count();
            counts.event_methods += class.methods.len();
            counts.generated_methods += class.generated_methods.len();
        }
        counts
    }
}

pub(crate) fn report(tools: &Tools, json: bool) -> Result<()> {
    let (version, mut modules) = read_bundle(File::open(tools.fabric_bundle()?)?, Scope::Events)?;
    match_catalog(&mut modules, &fabric_codegen::events())?;
    let summary = Counts::from_classes(modules.values().flat_map(|m| m.values()));
    let mut out = io::BufWriter::new(io::stdout().lock());
    if json {
        serde_json::to_writer_pretty(
            &mut out,
            &serde_json::json!({
                "version": version, "summary":summary, "modules":modules
            }),
        )?;
        writeln!(out)?;
    } else {
        writeln!(
            out,
            "Fabric API {version}     Generated / public static Event fields"
        )?;
        for (module, classes) in &modules {
            let counts = Counts::from_classes(classes.values());
            writeln!(
                out,
                "{module:43} {:3} / {:3}",
                counts.generated, counts.fields
            )?;
        }
        writeln!(
            out,
            "{:<43} {:3} / {:3}",
            "Total", summary.generated, summary.fields
        )?;
        writeln!(
            out,
            "{} / {} event-returning methods generated separately. Use --json for individual gaps.",
            summary.generated_methods, summary.event_methods
        )?;
    }
    Ok(out.flush()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_api_requires_the_entire_owner_chain_to_be_accessible() {
        let mut classes = Classes::new();
        for (child, parent) in [
            ("Public", None),
            ("Visible", Some("Public")),
            ("Hidden", Some("Private")),
            ("Deeper", Some("Hidden")),
        ] {
            classes.insert(
                child.to_owned(),
                Surface {
                    enclosing: parent.map(str::to_owned),
                    ..Surface::default()
                },
            );
        }
        visible_types(&mut classes);
        assert_eq!(classes.keys().collect::<Vec<_>>(), ["Public", "Visible"]);
    }

    #[test]
    fn screen_factories_require_the_public_static_descriptor() -> Result<()> {
        let event = fabric_codegen::events()
            .into_iter()
            .find(|e| e.screen_factory.is_some())
            .unwrap();
        let name = event.screen_factory.as_deref().unwrap();
        let key = format!("{name}{}", fabric_codegen::SCREEN_FACTORY_DESCRIPTOR);
        let mut class = Surface::default();
        class.methods.insert(key.clone(), Receiver::Instance);
        let mut modules = Modules::from([(
            event.module.clone(),
            Classes::from([(event.owner.clone(), class)]),
        )]);
        let events = std::slice::from_ref(&event);
        assert!(match_catalog(&mut modules, events).is_err());
        let class = modules
            .get_mut(&event.module)
            .unwrap()
            .get_mut(&event.owner)
            .unwrap();
        class.methods.remove(&key);
        class
            .methods
            .insert(format!("{name}(){EVENT}"), Receiver::Static);
        assert!(match_catalog(&mut modules, events).is_err());
        let class = modules
            .get_mut(&event.module)
            .unwrap()
            .get_mut(&event.owner)
            .unwrap();
        class.methods.insert(key, Receiver::Static);
        match_catalog(&mut modules, events)?;
        let counts = Counts::from_classes(modules[&event.module].values());
        assert_eq!(
            (
                counts.generated,
                counts.generated_methods,
                counts.event_methods
            ),
            (0, 1, 2)
        );
        assert!(match_catalog(&mut modules, events).is_err());
        Ok(())
    }

    #[test]
    fn catalog_entries_identify_one_exact_field_once() {
        let event = fabric_codegen::events().remove(0);
        let mut class = Surface::default();
        class.fields.insert(event.name.clone(), None);
        class.fields.insert("ANOTHER".into(), None);
        let mut modules = Modules::from([(
            event.module.clone(),
            Classes::from([(event.owner.clone(), class)]),
        )]);
        let mut wrong = event.clone();
        wrong.module += "-other";
        assert!(match_catalog(&mut modules, &[wrong]).is_err());
        match_catalog(&mut modules, std::slice::from_ref(&event)).unwrap();
        let counts = Counts::from_classes(modules[&event.module].values());
        assert_eq!((counts.generated, counts.fields), (1, 2));
        assert!(match_catalog(&mut modules, &[event]).is_err());
    }

    #[test]
    #[ignore = "requires the pinned Fabric API bundle in the managed cache"]
    fn pinned_event_inventory_matches_the_embedded_catalog() -> Result<()> {
        let tools = Tools::new(true)?;
        let (version, mut modules) =
            read_bundle(File::open(tools.fabric_bundle()?)?, Scope::Events)?;
        assert_eq!(version, "0.170.1+26.4.1");
        assert_eq!(modules.len(), 45);
        let events = fabric_codegen::events();
        let selected: usize = events
            .iter()
            .filter(|e| e.screen_factory.is_none() && e.model_factory.is_none())
            .map(|e| e.owners().count())
            .sum();
        match_catalog(&mut modules, &events)?;
        let counts = Counts::from_classes(modules.values().flat_map(|m| m.values()));
        assert_eq!((counts.top_level, counts.nested), (391, 322));
        assert_eq!((counts.fields, counts.event_methods), (200, 47));
        assert_eq!(counts.generated, selected);
        assert_eq!(counts.generated_methods, 35);
        Ok(())
    }
}
