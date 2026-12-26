//! Inventory every static declaration before choosing an implementation.
//! Bytecode is the type-checked input. A virtual call, reference, heap access,
//! class variable, monitor or unresolved dependency keeps the call on the JVM.
mod emit;
mod lower;
use anyhow::{Context, Result, ensure};
use cafebabe::{
    ClassAccessFlags, MethodAccessFlags as Flags, MethodInfo, attributes::AttributeData,
    bytecode::Opcode, constant_pool::MemberRef,
};
pub use emit::rust_type;
use heck::ToSnakeCase;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Cursor, Read, Seek},
    path::Path,
};
use zip::ZipArchive;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Method {
    pub module: String,
    pub owner: String,
    pub name: String,
    pub descriptor: String,
    pub accessible: bool,
    pub class_initializer: bool,
    pub dependencies: BTreeSet<String>,
    pub eligible: bool,
    pub rust: Option<String>,
    pub reason: Option<String>,
}

impl Method {
    pub fn id(&self) -> String {
        format!("{}.{}{}", self.owner, self.name, self.descriptor)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub struct Catalog {
    pub methods: Vec<Method>,
    // Bodies are local build inputs only, never part of the checked-in catalog.
    bodies: BTreeMap<String, String>,
    dependencies: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Default)]
struct Scan {
    declarations: BTreeMap<String, Method>,
    eligible: BTreeMap<String, BTreeSet<String>>,
    compiled: BTreeMap<String, String>,
    errors: BTreeMap<String, String>,
}

fn reference(call: &MemberRef<'_>) -> String {
    format!(
        "{}.{}{}",
        call.class_name.replace('/', "."),
        call.name_and_type.name,
        call.name_and_type.descriptor
    )
}

fn primitive(descriptor: &str) -> bool {
    descriptor.bytes().all(|c| b"()ZBCSIJFD".contains(&c))
}

// Classification is separate from emission. This prevents an unsupported
// arithmetic opcode from silently disappearing from the coverage denominator.
fn reject(
    method: &MethodInfo<'_>,
    code: &cafebabe::attributes::CodeData<'_>,
) -> Option<&'static str> {
    use Opcode::*;
    if method
        .access_flags
        .intersects(Flags::SYNCHRONIZED | Flags::NATIVE)
    {
        return Some("synchronization or native implementation");
    }
    if !primitive(&method.descriptor.to_string()) {
        return Some("reference, array or void signature");
    }
    if !code.exception_table.is_empty() {
        return Some("exception handler");
    }
    let Some(bytecode) = &code.bytecode else {
        return Some("no bytecode");
    };
    for (_, op) in &bytecode.opcodes {
        let reason = match op {
            Getstatic(_) | Putstatic(_) => "class variable access",
            Monitorenter | Monitorexit => "monitor",
            Athrow => "explicit Java exception",
            Invokeinterface(..) | Invokevirtual(_) | Invokespecial(_) | Invokedynamic(_) => {
                "dynamic or instance call"
            }
            Invokestatic(call) if !primitive(&call.name_and_type.descriptor) => {
                "callee uses references or returns void"
            }
            Getfield(_) | Putfield(_) | New(_) | Checkcast(_) | AconstNull | Aload(_)
            | Astore(_) | Anewarray(_) | Arraylength | Newarray(_) | Multianewarray(..)
            | Instanceof(_) => "heap or object access",
            _ => continue,
        };
        return Some(reason);
    }
    None
}

impl Scan {
    fn class(&mut self, module: &str, bytes: &[u8]) -> Result<()> {
        let info = cafebabe::parse_class(bytes)?;
        let owner = info.this_class.replace('/', ".");
        let accessible = info.access_flags.contains(ClassAccessFlags::PUBLIC);
        let class_initializer = info.methods.iter().any(|m| m.name == "<clinit>");
        for m in &info.methods {
            if !m.access_flags.contains(Flags::STATIC) || m.name == "<clinit>" {
                continue;
            }
            let public = m.access_flags.contains(Flags::PUBLIC);
            let descriptor = m.descriptor.to_string();
            if !public && !primitive(&descriptor) {
                continue;
            }
            let mut entry = Method {
                module: module.into(),
                owner: owner.clone(),
                name: m.name.to_string(),
                descriptor,
                accessible,
                class_initializer,
                dependencies: BTreeSet::new(),
                eligible: false,
                rust: None,
                reason: None,
            };
            let id = entry.id();
            if let Some(code) = m.attributes.iter().find_map(|a| match &a.data {
                AttributeData::Code(code) => Some(code),
                _ => None,
            }) {
                if let Some(bc) = &code.bytecode {
                    for (_, op) in &bc.opcodes {
                        if let Opcode::Invokestatic(call) = op {
                            entry.dependencies.insert(reference(call));
                        }
                    }
                }
                if let Some(reason) = reject(m, code) {
                    entry.reason = Some(reason.into());
                } else {
                    self.eligible.insert(id.clone(), entry.dependencies.clone());
                    match lower::translate(&entry, code) {
                        Ok(body) => {
                            self.compiled.insert(id.clone(), body);
                        }
                        Err(e) => {
                            self.errors.insert(id.clone(), e.to_string());
                        }
                    }
                }
            } else {
                entry.reason = Some("no Java body".into());
            }
            if public {
                if !accessible {
                    entry.reason = Some("owner is not public".into());
                }
                ensure!(
                    self.declarations.insert(id.clone(), entry).is_none(),
                    "duplicate static method {id}"
                );
            }
        }
        Ok(())
    }

    fn archive(&mut self, module: &str, reader: impl Read + Seek, nested: bool) -> Result<()> {
        let mut jar = ZipArchive::new(reader)?;
        let mut bytes = Vec::new();
        for i in 0..jar.len() {
            let mut file = jar.by_index(i)?;
            let name = file.name()?.into_owned();
            if nested && name.starts_with("META-INF/jars/") && name.ends_with(".jar") {
                bytes.clear();
                file.read_to_end(&mut bytes)?;
                self.archive(
                    name.trim_start_matches("META-INF/jars/")
                        .trim_end_matches(".jar"),
                    Cursor::new(&bytes),
                    false,
                )?;
            } else if name.ends_with(".class")
                && !name.starts_with("META-INF/")
                && !name.ends_with("module-info.class")
            {
                bytes.clear();
                file.read_to_end(&mut bytes)?;
                self.class(module, &bytes)
                    .with_context(|| format!("{module}: {name}"))?;
            }
        }
        Ok(())
    }

    fn finish(mut self) -> Catalog {
        let mut pure = BTreeSet::new();
        let mut native = BTreeSet::new();
        // Least fixed point excludes recursive cycles and unresolved calls.
        loop {
            let previous = (pure.len(), native.len());
            for (id, calls) in &self.eligible {
                if calls
                    .iter()
                    .all(|call| pure.contains(call) || lower::pure_java(call))
                {
                    pure.insert(id.clone());
                    if self.compiled.contains_key(id)
                        && calls
                            .iter()
                            .all(|call| native.contains(call) || lower::intrinsic(call).is_some())
                    {
                        native.insert(id.clone());
                    }
                }
            }
            if previous == (pure.len(), native.len()) {
                break;
            }
        }
        let mut names = BTreeMap::<(String, String), BTreeSet<String>>::new();
        for (id, m) in &self.declarations {
            if m.accessible && native.contains(id) {
                names
                    .entry((m.owner.clone(), m.name.clone()))
                    .or_default()
                    .insert(m.descriptor.clone());
            }
        }
        let mut rust_names = BTreeSet::new();
        for (id, m) in &mut self.declarations {
            if m.reason.is_some() {
                continue;
            }
            m.eligible = pure.contains(id);
            if !native.contains(id) {
                m.reason = Some(self.errors.remove(id).unwrap_or_else(|| {
                    let call = m
                        .dependencies
                        .iter()
                        .find(|s| !native.contains(*s) && lower::intrinsic(s).is_none());
                    format!(
                        "unproven or unsupported dependency {}",
                        call.map(String::as_str).unwrap_or("cycle")
                    )
                }));
                continue;
            }
            let module = m
                .owner
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_snake_case();
            let mut method = m.name.to_snake_case();
            let overloads = &names[&(m.owner.clone(), m.name.clone())];
            if overloads.len() > 1 {
                method.push('_');
                let args = &m.descriptor[1..m.descriptor.len() - 2];
                if !args.is_empty() && args.bytes().all(|c| c == args.as_bytes()[0]) {
                    if overloads
                        .iter()
                        .filter(|desc| {
                            desc[1..desc.len() - 2]
                                .bytes()
                                .all(|c| c == args.as_bytes()[0])
                        })
                        .count()
                        > 1
                    {
                        method.push_str(&format!("{}x", args.len()));
                    }
                    method.push_str(rust_type(args.as_bytes()[0]));
                } else {
                    method.push_str(&args.to_ascii_lowercase());
                }
            }
            let mut path = format!("{module}::{method}");
            if !rust_names.insert(path.clone()) {
                path = format!("{}_{}::{method}", module, lower::symbol(id));
                rust_names.insert(path.clone());
            }
            m.rust = Some(path);
        }
        self.compiled.retain(|id, _| native.contains(id));
        Catalog {
            methods: self.declarations.into_values().collect(),
            bodies: self.compiled,
            dependencies: self.eligible,
        }
    }
}

pub fn scan(game: &Path, api: &Path, loader: &Path) -> Result<Catalog> {
    let mut scan = Scan::default();
    for (module, jar, nested) in [
        ("minecraft", game, false),
        ("fabric-api", api, true),
        ("fabric-loader", loader, false),
    ] {
        scan.archive(module, File::open(jar)?, nested)?;
    }
    Ok(scan.finish())
}

impl Catalog {
    /// Include declarations widened by Loom while keeping runtime visibility
    /// and native eligibility tied to the original untransformed game.
    pub fn include_merged(&mut self, game: &Path) -> Result<()> {
        let mut scan = Scan::default();
        scan.archive("minecraft", File::open(game)?, false)?;
        let existing = self.methods.iter().map(Method::id).collect::<BTreeSet<_>>();
        for (id, mut m) in scan.declarations {
            if !existing.contains(&id) {
                m.accessible = false;
                m.reason = Some("public only in merged development classes".into());
                self.methods.push(m);
            }
        }
        self.methods.sort_by_cached_key(Method::id);
        Ok(())
    }
}

impl Catalog {
    pub fn owners(&self) -> BTreeSet<&str> {
        self.bodies
            .keys()
            .filter_map(|id| id.rsplit_once('.').map(|(owner, _)| owner))
            .collect()
    }
}
