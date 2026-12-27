//! Build a versioned API from Fabric and Minecraft source paired with bytecode.
#![forbid(unsafe_code)]
mod emit;
mod events;
pub mod filters;
mod index;
mod lists;
pub use index::{
    ApiEntry, EVENT_ADAPTERS, EventAdapter, ProjectedMember, RUST_OPERATIONS, RustOperation,
    lookup, projected_members,
};
mod parse;
/// Erased signature of Fabric's screen-scoped event accessors.
pub const SCREEN_FACTORY_DESCRIPTOR: &str =
    "(Lnet/minecraft/client/gui/screens/Screen;)Lnet/fabricmc/fabric/api/event/Event;";
/// Erased signature of a model plugin context's modifier factories.
pub const MODEL_FACTORY_DESCRIPTOR: &str = "()Lnet/fabricmc/fabric/api/event/Event;";
pub use events::model::model_adapters;
/// Erased signature of the per-item fluid provider factory.
pub const ITEM_FACTORY_DESCRIPTOR: &str =
    "(Lnet/minecraft/world/item/Item;)Lnet/fabricmc/fabric/api/event/Event;";
pub use events::screen::screen_adapters;
pub mod statics;
mod tags;
pub mod usage;
pub use events::{
    adapter, decoration_lifecycle, held_lifecycle, interaction_adapter, join_adapter,
    session_adapter,
};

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
const STATICS: &str = include_str!("../../fabric-bindings/src/statics.rs");

#[derive(Deserialize)]
/// A method supplied by a Fabric module or the game. The descriptor
/// disambiguates overloads and is checked against both source and bytecode.
struct ExternalMethod {
    #[serde(default)]
    is_static: bool,
    module: Option<String>,
    java: String,
    member: String,
    descriptor: String,
}

#[derive(Deserialize)]
struct Projection {
    private_writes: BTreeMap<String, ExternalMethod>,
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
    callback_only: bool,
    #[serde(default)]
    members: Vec<String>,
    #[serde(default)]
    writes: Vec<String>,
    #[serde(default)]
    rename: BTreeMap<String, String>,
    /// Additional operations on this view, declared by a different Java type.
    #[serde(default)]
    extensions: Vec<ExternalMethod>,
}

impl Class {
    // JDK and game-supplied library classes are outside the merged game JAR.
    // Only validated SAM parameters can introduce these borrowed views.
    fn callback_view(&self, name: &str, events: &[Event]) -> bool {
        let known = if self.java == "java.util.List" {
            lists::valid(name, self)
        } else {
            self.members.is_empty()
                && self.writes.is_empty()
                && matches!(
                    (name, self.java.as_str()),
                    (
                        "ServerCommandDispatcher" | "ClientCommandDispatcher",
                        "com.mojang.brigadier.CommandDispatcher"
                    ) | ("Instant", "java.time.Instant")
                        | ("GameProfile", "com.mojang.authlib.GameProfile")
                )
        };
        known
            && self.extensions.is_empty()
            && self.module.is_none()
            && !self.by_value
            && self.rename.is_empty()
            && events
                .iter()
                .any(|e| e.args.iter().any(|arg| arg.ty == name))
    }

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
    /// Fabric supplies a mutable context and expects modifications before return.
    #[serde(default)]
    ordered: bool,
    #[serde(default)]
    screen_factory: bool,
    #[serde(default)]
    model_factory: bool,
    #[serde(default)]
    item_factory: bool,
    /// A field in this owner is an exact alias, not another Fabric subscription.
    alias_owner: Option<String>,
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
    /// Run every listener and propagate consumption to the next.
    Consume,
    ModelOcclusion,
    ModelGeometry,
    AllTrue,
    FirstNonPass,
    FirstNonNull,
    FirstEventResult,
    FirstSleepingProblem,
    FirstItemStack,
    FirstAdvancement,
    FirstLootTable,
    PermissionRequest,
    PrepareOffline,
    CombinedFluids,
    ItemFluids,
    FirstTooltip,
    FirstTriState,
    Ordered,
    ChainComponent,
    ChainPosition,
    ChainText,
    ChainDirection,
}
impl Behavior {
    pub fn interaction(self) -> bool {
        matches!(self, Self::FirstNonPass | Self::FirstNonNull)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Event {
    pub owner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias_owner: Option<String>,
    /// Per-screen method name. Its result is recreated before each BEFORE_INIT.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_factory: Option<String>,
    /// Factory on Fabric's per-reload model plugin context.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_factory: Option<String>,
    pub name: String,
    pub module: String,
    pub client: bool,
    pub id: i32,
    pub args: Vec<Argument>,
    pub behavior: Behavior,
}

impl Behavior {
    /// A dedicated object array follows the last live input. The array stays
    /// inside this Java call, including nested or overlapping invocations.
    fn object_result(self) -> bool {
        matches!(
            self,
            Self::FirstItemStack
                | Self::FirstTooltip
                | Self::FirstAdvancement
                | Self::FirstLootTable
                | Self::ChainComponent
        )
    }

    fn projected_provider(self) -> bool {
        matches!(
            self,
            Self::PermissionRequest
                | Self::PrepareOffline
                | Self::CombinedFluids
                | Self::ItemFluids
        )
    }

    fn first_object(self) -> bool {
        self.object_result() && !matches!(self, Self::ChainComponent)
    }
}

impl Event {
    /// JVM fields which resolve to the same event, canonical owner first.
    pub fn owners(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.owner.as_str()).chain(self.alias_owner.as_deref())
    }

    pub fn loading_callback(&self) -> bool {
        self.module == "fabric-rendering-v1" && self.family() == "BuiltInBlockModelsCallback"
    }

    pub fn family(&self) -> &str {
        if self.model_factory.is_some() {
            return "ModelLoadingPlugin";
        }
        self.owner.rsplit('.').next().unwrap()
    }
    pub fn command_registration(&self) -> bool {
        self.owner == "net.fabricmc.fabric.api.command.v2.CommandRegistrationCallback"
            && self.name == "EVENT"
    }

    /// Fabric may deliver a disconnect from Netty's channelInactive before
    /// the main thread handles it. Configuration setup on both sides can
    /// also run in packet handling. Environment and delivery are independent.
    pub fn network_delivery(&self) -> bool {
        self.module == "fabric-networking-api-v1"
            && match (self.family(), self.name.as_str()) {
                ("ClientLoginConnectionEvents" | "ServerLoginConnectionEvents", _)
                | ("ClientConfigurationConnectionEvents", "INIT" | "START" | "READY")
                | ("ServerConfigurationConnectionEvents", "BEFORE_CONFIGURE" | "CONFIGURE") => true,
                (family, "REGISTER" | "UNREGISTER") => family.ends_with("ChannelEvents"),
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
        .chain(api.classes.into_values().flat_map(|c| {
            c.module
                .into_iter()
                .chain(c.extensions.into_iter().filter_map(|m| m.module))
        }))
        .chain(api.private_writes.into_values().filter_map(|w| w.module))
        .chain([tags::MODULE.to_owned()])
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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    conventions: tags::Families,
}

fn argument(api: &Projection, param: parse::Parameter) -> Result<Argument> {
    let parse::Parameter {
        descriptor,
        name,
        nullable,
        view,
    } = param;
    let descriptor = descriptor.as_str();
    let ty = match descriptor {
        "Ljava/lang/String;" => "String".into(),
        _ => {
            if let Some((_, _, name)) = parse::primitive(descriptor) {
                name.to_owned()
            } else {
                api.classes
                    .iter()
                    .find(|(name, c)| {
                        view.is_none_or(|view| *name == view) && c.matches_descriptor(descriptor)
                    })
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
    game: &mut Jars,
    events: &mut Vec<Event>,
) -> Result<()> {
    let mut jar = jar.inspect();
    let fields = if family.item_factory {
        ensure!(
            family.module == "fabric-transfer-api-v1"
                && !family.screen_factory
                && !family.ordered
                && !family.model_factory
                && family.alias_owner.is_none(),
            "invalid item provider family"
        );
        jar.item_factory(&family.owner, &family.names)?
    } else if family.model_factory {
        ensure!(
            family.module == "fabric-model-loading-api-v1"
                && !family.screen_factory
                && !family.ordered
                && family.alias_owner.is_none(),
            "invalid model family"
        );
        jar.model_factories(&family.owner, &family.names)?
    } else if family.screen_factory {
        ensure!(
            family.module == "fabric-screen-api-v1"
                && !family.ordered
                && family.alias_owner.is_none(),
            "invalid per-screen family"
        );
        jar.factories(&family.owner, &family.names)?
    } else {
        jar.members(&family.owner, &family.names, true)?
    };
    if let Some(owner) = &family.alias_owner {
        let aliases = jar.members(owner, &family.names, true)?;
        for alias in &aliases {
            let target = fields
                .iter()
                .find(|field| field.name == alias.name)
                .context("alias with no target")?;
            jar.check_alias(alias, target)?;
        }
    }
    for name in &family.names {
        let field = fields
            .iter()
            .find(|f| &f.name == name)
            .context("missing event field")?;
        let parse::Callback { args, behavior } = if family.item_factory {
            jar.check_item_provider(field, game)
        } else if family.model_factory {
            jar.check_model(field)
        } else if family.screen_factory {
            jar.check_factory(field)
        } else {
            jar.check_event(field, game)
        }
        .with_context(|| format!("validating {name}"))?;
        let behavior = if family.ordered {
            ensure!(
                behavior == Behavior::Notify,
                "ordered event {name} must return void"
            );
            Behavior::Ordered
        } else {
            behavior
        };
        let args = args
            .into_iter()
            .map(|param| argument(api, param))
            .collect::<Result<Vec<_>>>()?;
        let consumed = usize::from(behavior == Behavior::Consume);
        ensure!(
            args.iter().filter(|a| a.scalar()).count() <= 4 + consumed
                && args.iter().filter(|a| !a.scalar()).count()
                    + usize::from(behavior.object_result())
                    + consumed
                    <= 6,
            "too many arguments to {name}"
        );
        let id = i32::try_from(events.len())?;
        ensure!(
            id < 256,
            "too many events for the native subscription table"
        );
        events.push(Event {
            owner: family.owner.clone(),
            alias_owner: family.alias_owner.clone(),
            screen_factory: family.screen_factory.then(|| name.clone()),
            model_factory: family.model_factory.then(|| name.clone()),
            name: if family.screen_factory || family.model_factory || family.item_factory {
                use heck::ToShoutySnakeCase;
                name.to_shouty_snake_case()
            } else {
                name.clone()
            },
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
    if let Some(file) = stage_if_changed(path, bytes)? {
        file.persist(path)?;
    }
    Ok(())
}

fn unchanged(path: &Path, bytes: &[u8]) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(info) => {
            ensure!(
                info.is_file() || info.is_symlink(),
                "expected file output at {}",
                path.display()
            );
            if !info.is_file() || info.len() != bytes.len() as u64 {
                return Ok(false);
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    }
    // Bound comparison memory independently of native artifact size.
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
}

/// Prepare changed bytes beside their destination without replacing it.
/// Callers can validate a group of outputs before publishing any of them.
/// Persist the returned file at `path` to publish, or drop it to discard.
pub fn stage_if_changed(path: &Path, bytes: &[u8]) -> Result<Option<tempfile::NamedTempFile>> {
    if unchanged(path, bytes)? {
        return Ok(None);
    }
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(dir)?;
    staged.write_all(bytes)?;
    Ok(Some(staged))
}

// Stage all changes before the first rename. A staging error leaves every
// previous output intact. Individual renames are atomic, the group is not.
fn write_checked(outputs: &[(PathBuf, &str)], check: bool) -> Result<()> {
    let mut pending = Vec::new();
    for (i, (path, source)) in outputs.iter().enumerate() {
        ensure!(
            !outputs[..i].iter().any(|(other, _)| path == other),
            "duplicate binding output: {}",
            path.display()
        );
        if check {
            ensure!(
                unchanged(path, source.as_bytes())?,
                "stale {}, run cargo fabric generate",
                path.display()
            );
        } else if let Some(file) = stage_if_changed(path, source.as_bytes())? {
            pending.push((path, file));
        }
    }
    for (path, file) in pending {
        file.persist(path)
            .with_context(|| format!("publishing {}", path.display()))?;
    }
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
    generate_with_statics(inputs, report_file, output, None, check)
}

/// Hash and publish fresh static signatures alongside the bindings they describe.
/// With `None`, keep the embedded static API and leave `statics.rs` untouched.
pub fn generate_with_statics(
    inputs: BindingInputs,
    report_file: &Path,
    output: &Path,
    statics: Option<&str>,
    check: bool,
) -> Result<()> {
    let mut game = Jars::new(&inputs.game, &inputs.game_sources)?;
    let mut jars = BTreeMap::new();
    for (name, module) in inputs.modules {
        jars.insert(name, Jars::new(&module.classes, &module.sources)?);
    }
    let api = projection();
    let mut report = Report {
        conventions: tags::collect(
            jars.get_mut(tags::MODULE)
                .context("missing Fabric convention tags")?,
            &mut game,
        )?,
        ..Report::default()
    };
    // Private hot paths must still match the versioned Java source and bytecode.
    // They deliberately do not expose cacheable public view methods.
    for (key, write) in &api.private_writes {
        let jar = match write.module.as_ref() {
            Some(module) => jars.get_mut(module).context("missing write module")?,
            None => &mut game,
        };
        let methods = jar.inspect().external_method(write)?;
        exact_external(write, methods).with_context(|| format!("invalid private write {key}"))?;
    }
    for (name, class) in &api.classes {
        if class.callback_only {
            continue;
        }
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
                selected.is_empty() && class.extensions.is_empty(),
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
                // A static extension takes the receiver as the first Java
                // parameter. Expose it as an instance method so the object,
                // result and JNI environment share a callback frame.
                for method in &class.extensions {
                    ensure!(
                        !members.iter().any(|m| m.name == method.member),
                        "conflicting extension {name}.{}",
                        method.member
                    );
                    let module = method.module.as_ref().context("missing extension module")?;
                    let extension = jars.get_mut(module).context("unknown extension module")?;
                    let found = extension.inspect().external_method(method)?;
                    members.push(checked_extension(class, method, found)?);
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
        if let Err(e) = event_family(&api, family, jar, &mut game, &mut report.events) {
            report.unsupported.push(format!("{}: {e:#}", family.owner));
        }
    }
    for (name, class) in &api.classes {
        if class.callback_only {
            if class.callback_view(name, &report.events) {
                report
                    .generated
                    .insert(name.clone(), lists::members(&api, name)?);
            } else {
                report
                    .unsupported
                    .push(format!("invalid or unused callback view {name}"));
            }
        }
    }
    write_if_changed(report_file, &serde_json::to_vec_pretty(&report)?)?;
    ensure!(
        report.unsupported.is_empty(),
        "binding validation failed:\n{}",
        report.unsupported.join("\n")
    );
    let digest = write_bindings(&api, &report, output, statics, check)?;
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

// The source and class parser already agreed on the JVM signature and
// invocation kind of each overload. Select exactly the declared method.
fn exact_external(method: &ExternalMethod, mut found: Vec<parse::Member>) -> Result<parse::Member> {
    found.retain(|m| {
        m.name == method.member
            && m.owner == method.java.replace('.', "/")
            && m.is_method
            && m.descriptor == method.descriptor
    });
    ensure!(
        found.len() == 1,
        "missing or ambiguous external method {}.{} {}",
        method.java,
        method.member,
        method.descriptor
    );
    Ok(found.pop().unwrap())
}

fn checked_extension(
    class: &Class,
    method: &ExternalMethod,
    found: Vec<parse::Member>,
) -> Result<parse::Member> {
    let mut member = exact_external(method, found)?;
    if method.is_static {
        // For now, only factory methods taking just the original view are
        // supported. The exact receiver descriptor matters for JNI safety.
        let expected = format!("(L{};)L", class.java.replace('.', "/"));
        ensure!(
            member.parameters.len() == 1
                && !member.nullable
                && member.descriptor.starts_with(&expected),
            "expected a non-null factory over {} for {}.{}",
            class.java,
            method.java,
            method.member
        );
        member.parameters.clear();
    }
    // A new builder is mutable and must never be shared via the read cache.
    member.write = true;
    Ok(member)
}

#[test]
fn component_writes_select_the_exact_stack_overload_once() {
    let api = projection();
    let spec = &api.private_writes["content.components.set.v1"];
    let write = Member {
        name: "set".into(),
        descriptor:
            "(Lnet/minecraft/core/component/DataComponentType;Ljava/lang/Object;)Ljava/lang/Object;"
                .into(),
        owner: "net/minecraft/world/item/ItemStack".into(),
        nullable: true,
        java_type: "java.lang.Object".into(),
        parameters: vec!["DataComponentType<T>".into(), "java.lang.Object".into()],
        is_method: true,
        write: false,
    };
    let mut typed = write.clone();
    typed.descriptor =
        "(Lnet/minecraft/core/component/TypedDataComponent;)Ljava/lang/Object;".into();
    typed.parameters = vec!["TypedDataComponent<T>".into()];
    let result = exact_external(spec, vec![typed.clone(), write.clone()]).unwrap();
    assert_eq!(result.descriptor, write.descriptor);
    assert!(exact_external(spec, vec![typed]).is_err());
    assert!(exact_external(spec, vec![write.clone(), write.clone()]).is_err());
    let mut foreign = write.clone();
    foreign.owner = "some/OtherStack".into();
    assert!(exact_external(spec, vec![foreign]).is_err());
    let mut field = write;
    field.is_method = false;
    assert!(exact_external(spec, vec![field]).is_err());
}

#[test]
fn factories_reject_descriptor_drift_and_foreign_receivers() {
    let mut api = projection();
    let class = api.classes.get_mut("Advancement").unwrap();
    let mut spec = class.extensions.remove(0);
    let mut copy = parse::Member {
        name: spec.member.clone(),
        descriptor: spec.descriptor.clone(),
        owner: spec.java.replace('.', "/"),
        nullable: false,
        java_type: "Advancement.Builder".into(),
        parameters: vec!["Advancement".into()],
        is_method: true,
        write: false,
    };
    let valid = checked_extension(class, &spec, vec![copy.clone()]).unwrap();
    assert!(valid.parameters.is_empty() && valid.write);
    assert_eq!(valid.descriptor, spec.descriptor);
    copy.nullable = true;
    assert!(checked_extension(class, &spec, vec![copy.clone()]).is_err());
    copy.nullable = false;
    copy.descriptor = copy.descriptor.replace(
        "(Lnet/minecraft/advancements/Advancement;",
        "(Ljava/lang/Object;",
    );
    assert!(checked_extension(class, &spec, vec![copy.clone()]).is_err());
    spec.descriptor.clone_from(&copy.descriptor);
    assert!(checked_extension(class, &spec, vec![copy]).is_err());
}

fn write_bindings(
    api: &Projection,
    report: &Report,
    output: &Path,
    statics: Option<&str>,
    check: bool,
) -> Result<String> {
    let schema = serde_json::to_string(report)?;
    let digest = usage::schema_fingerprint(&schema, statics.unwrap_or(STATICS));
    let all = usage::plan(
        api,
        report,
        usage::Selection {
            api: digest.clone(),
            mode: usage::Mode::Full,
            calls: BTreeSet::new(),
        },
    )?;
    let generated = emit::bindings(api, report, &all, false)?;
    let facade = emit::bindings(api, report, &all, true)?;
    let event_api = events::api(&report.events)?;
    let tag_api = tags::api(&report.conventions)?;
    let mut outputs: Vec<(PathBuf, &str)> = vec![
        (output.with_file_name("catalog.json"), &schema),
        (output.with_file_name("signatures.rs"), &facade),
        (output.with_file_name("event_api.rs"), &event_api),
        (output.with_file_name("tag_api.rs"), &tag_api),
    ];
    if let Some(source) = statics {
        outputs.push((output.with_file_name("statics.rs"), source));
    }
    outputs.push((output.to_owned(), &generated));
    write_checked(&outputs, check)?;
    Ok(digest)
}

#[test]
fn invalid_binding_output_keeps_all_siblings_intact() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let names = [
        "catalog.json",
        "signatures.rs",
        "event_api.rs",
        "tag_api.rs",
        "statics.rs",
    ];
    for name in names {
        fs::write(dir.path().join(name), "previous")?;
    }
    let output = dir.path().join("generated.rs");
    fs::create_dir(&output)?;
    let error = write_bindings(&projection(), &catalog(), &output, Some("new"), false).unwrap_err();
    assert!(error.to_string().contains("generated.rs"));
    assert!(output.is_dir());
    for name in names {
        assert_eq!(fs::read_to_string(dir.path().join(name))?, "previous");
    }
    assert_eq!(fs::read_dir(dir.path())?.count(), names.len() + 1);
    Ok(())
}

#[test]
fn duplicate_binding_outputs_are_not_published() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("statics.rs");
    let error = write_checked(&[(path.clone(), "a"), (path, "b")], false).unwrap_err();
    assert!(error.to_string().contains("duplicate binding output"));
    assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    Ok(())
}

#[test]
fn regeneration_hashes_fresh_statics_in_one_pass() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let output = dir.path().join("generated.rs");
    let path = dir.path().join("statics.rs");
    let fresh = "// replacement for the embedded static signatures\n";
    let api = projection();
    let report = catalog();
    let embedded = usage::fingerprint();
    fs::write(&path, "stale")?;
    let digest = write_bindings(&api, &report, &output, Some(fresh), false)?;
    assert_ne!(digest, embedded);
    assert_eq!(digest, usage::schema_fingerprint(CATALOG, fresh));
    assert_eq!(fs::read_to_string(&path)?, fresh);
    let id = u64::from_str_radix(&digest, 16)?;
    for name in ["generated.rs", "signatures.rs"] {
        let source = fs::read_to_string(dir.path().join(name))?;
        assert!(source.contains(&format!("{id}u64")), "{name}");
    }
    write_bindings(&api, &report, &output, Some(fresh), true)?;
    fs::write(&path, "stale")?;
    let error = write_bindings(&api, &report, &output, Some(fresh), true).unwrap_err();
    assert!(error.to_string().contains("statics.rs"));
    assert_eq!(fs::read_to_string(&path)?, "stale");
    fs::write(&path, fresh)?;
    let tags = dir.path().join("tag_api.rs");
    fs::write(&tags, "stale")?;
    let error = write_bindings(&api, &report, &output, Some(fresh), true).unwrap_err();
    assert!(error.to_string().contains("tag_api.rs"));
    assert_eq!(fs::read_to_string(tags)?, "stale");
    assert_eq!(usage::fingerprint(), embedded);
    let mut selected = usage::Selection::new(usage::Mode::Selected, BTreeSet::new());
    selected.api = digest;
    assert!(selected.plan().is_err());
    Ok(())
}
