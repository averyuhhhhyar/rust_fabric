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

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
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
    /// Specialized Rust operations do not have numbered event IDs.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    adapter_methods: BTreeMap<String, &'static str>,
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

/// Match methods by the same JVM descriptor and receiver that the adapter
/// uses. Returning an Event by itself does not identify a registration.
fn registration_method(event: &fabric_codegen::Event) -> Option<(&str, &'static str, Receiver)> {
    use fabric_codegen::{
        Behavior, ITEM_FACTORY_DESCRIPTOR, MODEL_FACTORY_DESCRIPTOR, SCREEN_FACTORY_DESCRIPTOR,
    };
    if event.behavior == Behavior::ItemFluids {
        Some((
            "combinedItemApiProvider",
            ITEM_FACTORY_DESCRIPTOR,
            Receiver::Static,
        ))
    } else if let Some(name) = &event.model_factory {
        Some((name, MODEL_FACTORY_DESCRIPTOR, Receiver::Instance))
    } else {
        event
            .screen_factory
            .as_deref()
            .map(|name| (name, SCREEN_FACTORY_DESCRIPTOR, Receiver::Static))
    }
}

fn match_catalog(modules: &mut Modules, events: &[fabric_codegen::Event]) -> Result<()> {
    for event in events {
        for owner in event.owners() {
            let class = modules
                .get_mut(&event.module)
                .and_then(|classes| classes.get_mut(owner))
                .with_context(|| format!("missing event owner {owner}"))?;
            if let Some((name, descriptor, receiver)) = registration_method(event) {
                let key = format!("{name}{descriptor}");
                ensure!(
                    class.methods.get(&key) == Some(&receiver),
                    "missing {receiver:?} event factory {owner}.{key}"
                );
                ensure!(
                    !class.adapter_methods.contains_key(&key)
                        && class.generated_methods.insert(key, event.id).is_none(),
                    "duplicate event registration for {owner}.{name}"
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

/// Restrict specialized routes to their exact Fabric overload. In particular,
/// matching the return type alone would credit unrelated event factories.
fn match_adapters(modules: &mut Modules, adapters: &[fabric_codegen::EventAdapter]) -> Result<()> {
    for adapter in adapters {
        let owner = adapter.owner;
        let class = modules
            .get_mut(adapter.module)
            .and_then(|classes| classes.get_mut(owner))
            .with_context(|| format!("missing adapter owner {owner} in {}", adapter.module))?;
        let signature = adapter.signature();
        let receiver = if adapter.is_static {
            Receiver::Static
        } else {
            Receiver::Instance
        };
        ensure!(
            class.methods.get(&signature) == Some(&receiver),
            "missing {receiver:?} event adapter {owner}.{signature}"
        );
        ensure!(
            !class.generated_methods.contains_key(&signature)
                && !class.adapter_methods.contains_key(&signature),
            "duplicate route for {owner}.{signature}"
        );
        class.adapter_methods.insert(signature, adapter.key);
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
    adapter_methods: usize,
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
            counts.adapter_methods += class.adapter_methods.len();
        }
        counts
    }
}

fn write_table(
    mut out: impl Write,
    version: &str,
    modules: &Modules,
    summary: Counts,
) -> Result<()> {
    writeln!(
        out,
        "Fabric API {version}     Generated / public event declarations"
    )?;
    writeln!(out, "{:43}   Fields      Methods", "Module")?;
    let mut row = |label: &str, counts: Counts| {
        writeln!(
            out,
            "{label:43} {:3} / {:3}   {:3} / {:3}",
            counts.generated, counts.fields, counts.generated_methods, counts.event_methods
        )
    };
    for (module, classes) in modules {
        row(module, Counts::from_classes(classes.values()))?;
    }
    let adapters = summary.adapter_methods;
    row("Total", summary)?;
    if adapters != 0 {
        writeln!(
            out,
            "{adapters} additional methods have specialized Rust adapters. See adapter_methods in --json."
        )?;
    }
    writeln!(
        out,
        "Fields are static. Methods return events for a receiver or arguments. Use --json for individual gaps."
    )?;
    Ok(())
}

pub(crate) fn report(tools: &Tools, json: bool) -> Result<()> {
    let (version, mut modules) = read_bundle(File::open(tools.fabric_bundle()?)?, Scope::Events)?;
    match_catalog(&mut modules, &fabric_codegen::events())?;
    match_adapters(&mut modules, fabric_codegen::EVENT_ADAPTERS)?;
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
        write_table(&mut out, &version, &modules, summary)?;
    }
    Ok(out.flush()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_report_shows_partial_method_and_field_coverage_per_module() -> Result<()> {
        let mut class = Surface::default();
        class.fields.insert("A".into(), Some(0));
        class.fields.insert("B".into(), None);
        class.methods.insert("first".into(), Receiver::Static);
        class.methods.insert("second".into(), Receiver::Instance);
        class.methods.insert("third".into(), Receiver::Instance);
        class.generated_methods.insert("second".into(), 1);
        let modules = Modules::from([
            ("events".into(), Classes::from([("a.A".into(), class)])),
            ("empty".into(), Classes::new()),
        ]);
        let summary = Counts::from_classes(modules.values().flat_map(|m| m.values()));
        let mut bytes = Vec::new();
        write_table(&mut bytes, "test", &modules, summary)?;
        let report = String::from_utf8(bytes)?;
        let rows = report
            .lines()
            .skip(2)
            .take(3)
            .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            [
                "empty 0 / 0 0 / 0",
                "events 1 / 2 1 / 3",
                "Total 1 / 2 1 / 3"
            ]
        );
        Ok(())
    }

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
    fn event_methods_require_the_exact_descriptor_and_receiver() -> Result<()> {
        let events = fabric_codegen::events();
        let factories = events.iter().filter_map(|event| {
            let (name, desc, receiver) = registration_method(event)?;
            Some((event, name, desc, receiver))
        });
        let mut statics = 0;
        let mut instances = 0;
        for (event, name, descriptor, receiver) in factories {
            let other = match receiver {
                Receiver::Static => {
                    statics += 1;
                    Receiver::Instance
                }
                Receiver::Instance => {
                    instances += 1;
                    Receiver::Static
                }
            };
            let key = format!("{name}{descriptor}");
            let modules_with = |k: &str, kind: Receiver| {
                let mut class = Surface::default();
                class.methods.insert(k.into(), kind);
                Modules::from([(
                    event.module.clone(),
                    Classes::from([(event.owner.clone(), class)]),
                )])
            };
            let selection = std::slice::from_ref(event);
            assert!(match_catalog(&mut modules_with(&key, other), selection).is_err());
            let different = format!("{name}(D){EVENT}");
            assert!(match_catalog(&mut modules_with(&different, receiver), selection).is_err());
            let mut modules = modules_with(&key, receiver);
            let class = modules
                .get_mut(&event.module)
                .unwrap()
                .get_mut(&event.owner)
                .unwrap();
            class.methods.insert(different, receiver);
            match_catalog(&mut modules, selection)?;
            let class = &modules[&event.module][&event.owner];
            assert_eq!(class.generated_methods.get(&key), Some(&event.id));
            let counts = Counts::from_classes(std::iter::once(class));
            assert_eq!(
                (
                    counts.generated,
                    counts.generated_methods,
                    counts.event_methods
                ),
                (0, 1, 2)
            );
            assert!(match_catalog(&mut modules, selection).is_err());
        }
        assert_eq!((statics, instances), (29, 7));
        Ok(())
    }

    #[test]
    fn adapter_routes_match_receiver_overload_and_unique_declaration() -> Result<()> {
        let instance = fabric_codegen::EVENT_ADAPTERS
            .iter()
            .find(|a| !a.is_static)
            .unwrap();
        let routes = std::slice::from_ref(instance);
        let key = instance.signature();
        let mut modules = Modules::new();
        assert!(match_adapters(&mut modules, routes).is_err());
        let mut class = Surface::default();
        class.methods.insert(key.clone(), Receiver::Static);
        class
            .methods
            .insert(format!("{}(){EVENT}", instance.method), Receiver::Instance);
        modules
            .entry(instance.module.to_owned())
            .or_default()
            .insert(instance.owner.to_owned(), class);
        assert!(match_adapters(&mut modules, routes).is_err());
        fn owner(m: &mut Modules) -> &mut Surface {
            m.values_mut().next().unwrap().values_mut().next().unwrap()
        }
        owner(&mut modules)
            .methods
            .insert(key.clone(), Receiver::Instance);
        owner(&mut modules)
            .generated_methods
            .insert(key.clone(), 123);
        assert!(match_adapters(&mut modules, routes).is_err());
        owner(&mut modules).generated_methods.clear();
        match_adapters(&mut modules, routes)?;
        assert!(match_adapters(&mut modules, routes).is_err());
        assert_eq!(
            owner(&mut modules).adapter_methods,
            BTreeMap::from([(key, instance.key)])
        );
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
        match_catalog(&mut modules, &events)?;
        match_adapters(&mut modules, fabric_codegen::EVENT_ADAPTERS)?;
        let counts = Counts::from_classes(modules.values().flat_map(|m| m.values()));
        assert_eq!((counts.top_level, counts.nested), (391, 322));
        assert_eq!((counts.fields, counts.event_methods), (200, 47));
        assert_eq!(counts.generated, 200);
        // 28 screen hooks, seven model modifiers and one item-keyed provider.
        assert_eq!(counts.generated_methods, 28 + 7 + 1);
        assert_eq!(counts.adapter_methods, 11);
        assert_eq!(
            counts.generated_methods + counts.adapter_methods,
            counts.event_methods
        );
        Ok(())
    }
}
