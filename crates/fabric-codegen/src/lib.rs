//! Build a versioned API from Fabric and Minecraft source paired with bytecode.
#![forbid(unsafe_code)]
mod emit;
mod events;
pub mod filters;
mod index;
pub use index::{ApiEntry, lookup};
mod parse;
pub mod statics;
pub mod usage;
pub use events::{adapter, held_lifecycle, interaction_adapter, join_adapter, session_adapter};

use anyhow::{Context, Result, ensure};
use parse::{Jars, Member};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const PROJECTION: &str = include_str!("../../../versions/26.4.1.json");
const CATALOG: &str = include_str!("../../fabric-bindings/src/catalog.json");

#[derive(Deserialize)]
struct Projection {
    classes: BTreeMap<String, Class>,
    events: Vec<Family>,
}
#[derive(Deserialize)]
struct Class {
    java: String,
    module: Option<String>,
    #[serde(default)]
    by_value: bool,
    #[serde(default)]
    members: Vec<String>,
    #[serde(default)]
    writes: Vec<String>,
    #[serde(default)]
    rename: BTreeMap<String, String>,
}

impl Class {
    // Compare the binary name directly. A plan visits every candidate class
    // for each member, including primitives that cannot name a class.
    fn matches_descriptor(&self, descriptor: &str) -> bool {
        descriptor.len() == self.java.len() + 2
            && descriptor
                .strip_prefix('L')
                .and_then(|s| s.strip_suffix(';'))
                .is_some_and(|s| s.split('/').eq(self.java.split('.')))
    }
}

#[derive(Deserialize)]
struct Family {
    owner: String,
    names: Vec<String>,
    module: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Argument {
    pub ty: String,
    pub name: String,
    pub by_value: bool,
    pub nullable: bool,
}

impl Argument {
    pub fn scalar(&self) -> bool {
        self.by_value || matches!(self.ty.as_str(), "bool" | "i32" | "i64" | "f32" | "f64")
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Behavior {
    Notify,
    StopOnFalse,
    StopOnTrue,
    AllTrue,
    FirstNonPass,
    FirstNonNull,
}
impl Behavior {
    pub fn interaction(self) -> bool {
        matches!(self, Self::FirstNonPass | Self::FirstNonNull)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Event {
    pub owner: String,
    pub name: String,
    pub module: String,
    pub client: bool,
    pub id: i32,
    pub args: Vec<Argument>,
    pub behavior: Behavior,
}

impl Event {
    pub fn family(&self) -> &str {
        self.owner.rsplit('.').next().unwrap()
    }
    /// Fabric may deliver a disconnect from Netty's channelInactive before
    /// the main thread handles it. Configuration setup on both sides can
    /// also run in packet handling. Environment and delivery are independent.
    pub fn network_delivery(&self) -> bool {
        self.module == "fabric-networking-api-v1"
            && match (self.family(), self.name.as_str()) {
                ("ClientConfigurationConnectionEvents", "INIT" | "START")
                | ("ServerConfigurationConnectionEvents", "BEFORE_CONFIGURE" | "CONFIGURE") => true,
                (family, "DISCONNECT") => family.ends_with("ConnectionEvents"),
                _ => false,
            }
    }

    pub fn key(&self) -> String {
        format!("event.{}.{}", self.family(), self.name)
    }
}

fn projection() -> Projection {
    serde_json::from_str(PROJECTION).expect("checked projection")
}
fn catalog() -> Report {
    serde_json::from_str(CATALOG).expect("checked API catalog")
}
pub fn events() -> Vec<Event> {
    catalog().events
}

pub fn modules() -> Vec<String> {
    let api = projection();
    api.events
        .into_iter()
        .map(|e| e.module)
        .chain(api.classes.into_values().filter_map(|c| c.module))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Resolved bytecode and matching sources, checked by the packager before parsing.
#[derive(Serialize, Deserialize)]
pub struct BindingInputs {
    pub game: PathBuf,
    pub game_sources: PathBuf,
    pub modules: BTreeMap<String, BindingModule>,
}

#[derive(Serialize, Deserialize)]
pub struct BindingModule {
    pub classes: PathBuf,
    pub sources: PathBuf,
}

#[derive(Serialize, Deserialize, Default)]
struct Report {
    generated: BTreeMap<String, Vec<Member>>,
    values: BTreeMap<String, Vec<String>>,
    events: Vec<Event>,
    unsupported: Vec<String>,
}

fn argument(api: &Projection, descriptor: &str, nullable: bool, name: String) -> Result<Argument> {
    let ty = match descriptor {
        "Ljava/lang/String;" => "String".into(),
        _ => {
            if let Some((_, _, name)) = parse::primitive(descriptor) {
                name.to_owned()
            } else {
                api.classes
                    .iter()
                    .find(|(_, c)| c.matches_descriptor(descriptor))
                    .map(|(name, _)| name.to_owned())
                    .with_context(|| format!("unbound Fabric argument {descriptor}"))?
            }
        }
    };
    let by_value = api.classes.get(&ty).is_some_and(|c| c.by_value);
    Ok(Argument {
        ty,
        nullable,
        name,
        by_value,
    })
}

fn event_family(
    api: &Projection,
    family: &Family,
    jar: &mut Jars,
    events: &mut Vec<Event>,
) -> Result<()> {
    let mut jar = jar.inspect();
    let fields = jar.members(&family.owner, &family.names, true)?;
    for name in &family.names {
        let field = fields
            .iter()
            .find(|f| &f.name == name)
            .context("missing event field")?;
        let parse::Callback { args, behavior } = jar
            .check_event(field)
            .with_context(|| format!("validating {name}"))?;
        let args = args
            .into_iter()
            .map(|(desc, null, name)| argument(api, &desc, null, name))
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            args.iter().filter(|a| a.scalar()).count() <= 4
                && args.iter().filter(|a| !a.scalar()).count() <= 6,
            "too many arguments to {name}"
        );
        let id = i32::try_from(events.len())?;
        ensure!(
            id < 256,
            "too many events for the native subscription table"
        );
        events.push(Event {
            owner: family.owner.clone(),
            name: name.clone(),
            module: family.module.clone(),
            client: family.owner.contains(".client."),
            id,
            args,
            behavior,
        });
    }
    Ok(())
}

/// Publish a generated artifact atomically without advancing an unchanged
/// file's modification time. Callers create the containing directory.
pub fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<()> {
    // An exported native library can be much larger than a source report.
    // Bound comparison memory independently of the artifact size.
    let unchanged = || -> std::io::Result<bool> {
        let info = path.symlink_metadata()?;
        if !info.is_file() || info.len() != bytes.len() as u64 {
            return Ok(false);
        }
        let mut file = fs::File::open(path)?;
        let mut buf = [0_u8; 8192];
        for chunk in bytes.chunks(buf.len()) {
            let part = &mut buf[..chunk.len()];
            file.read_exact(part)?;
            if part != chunk {
                return Ok(false);
            }
        }
        Ok(file.read(&mut buf[..1])? == 0)
    };
    if unchanged().unwrap_or(false) {
        return Ok(());
    }
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    staged.write_all(bytes)?;
    staged.persist(path)?;
    Ok(())
}

fn write_checked(path: &Path, generated: &str, check: bool) -> Result<()> {
    if !check {
        return write_if_changed(path, generated.as_bytes());
    }
    ensure!(
        fs::read_to_string(path).is_ok_and(|prev| prev == generated),
        "stale {}, run cargo fabric generate",
        path.display()
    );
    Ok(())
}

/// The checked-in schema keeps regular builds independent of Java and Loom.
pub fn generate(inputs_file: &Path, output: &Path, check: bool) -> Result<()> {
    let inputs: BindingInputs = serde_json::from_slice(&fs::read(inputs_file)?)?;
    generate_resolved(
        inputs,
        &inputs_file.with_extension("report.json"),
        output,
        check,
    )
}

/// Generate from the exact verified paths selected by the caller. A concurrent
/// update of the project's diagnostic manifest cannot redirect this invocation.
pub fn generate_resolved(
    inputs: BindingInputs,
    report_file: &Path,
    output: &Path,
    check: bool,
) -> Result<()> {
    let mut game = Jars::new(&inputs.game, &inputs.game_sources)?;
    let mut jars = BTreeMap::new();
    for (name, module) in inputs.modules {
        jars.insert(name, Jars::new(&module.classes, &module.sources)?);
    }
    let api = projection();
    let mut report = Report::default();
    for (name, class) in &api.classes {
        let selected = class
            .members
            .iter()
            .chain(&class.writes)
            .cloned()
            .collect::<Vec<_>>();
        let jar = match class.module.as_ref() {
            Some(module) => jars.get_mut(module).context("missing Fabric module")?,
            None => &mut game,
        };
        let mut jar = jar.inspect();
        if class.by_value {
            ensure!(
                selected.is_empty(),
                "enum {name} must have no direct object methods"
            );
            report
                .values
                .insert(name.clone(), jar.constants(&class.java)?);
        }
        match jar.members(&class.java, &selected, false) {
            Ok(mut members) => {
                for m in &mut members {
                    m.write = class.writes.contains(&m.name);
                }
                report.generated.insert(name.clone(), members);
            }
            Err(e) => report.unsupported.push(format!("{name}: {e:#}")),
        }
    }
    for family in &api.events {
        let jar = jars
            .get_mut(&family.module)
            .context("missing Fabric API module")?;
        if let Err(e) = event_family(&api, family, jar, &mut report.events) {
            report.unsupported.push(format!("{}: {e:#}", family.owner));
        }
    }
    write_if_changed(report_file, &serde_json::to_vec_pretty(&report)?)?;
    ensure!(
        report.unsupported.is_empty(),
        "binding validation failed:\n{}",
        report.unsupported.join("\n")
    );
    let schema = serde_json::to_string(&report)?;
    let digest = usage::schema_fingerprint(&schema);
    let all = usage::plan(
        &api,
        &report,
        usage::Selection {
            api: digest.clone(),
            mode: usage::Mode::Full,
            calls: BTreeSet::new(),
        },
    )?;
    let generated = emit::bindings(&api, &report, &all, false)?;
    let facade = emit::bindings(&api, &report, &all, true)?;
    let event_api = events::api(&report.events)?;
    write_checked(&output.with_file_name("catalog.json"), &schema, check)?;
    write_checked(&output.with_file_name("signatures.rs"), &facade, check)?;
    write_checked(&output.with_file_name("event_api.rs"), &event_api, check)?;
    write_checked(output, &generated, check)?;
    println!(
        "Validated {} types, {} members and {} events in {} Fabric modules. API {}. Report at {}",
        report.generated.len(),
        report.generated.values().map(Vec::len).sum::<usize>(),
        report.events.len(),
        jars.len(),
        digest,
        report_file.display()
    );
    Ok(())
}
