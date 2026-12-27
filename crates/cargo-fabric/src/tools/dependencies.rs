//! Classpaths for isolated development tools. POM mediation happens when the
//! lock is authored. A build walks only exact edges under the requested root.
use super::{Download, Manifest, Tools, versions};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use zip::ZipArchive;

#[cfg(test)]
mod tests;

const ENGINEHUB: &str = "https://repo.enginehub.org/libs-release";
const CENTRAL: &str = "https://repo.maven.apache.org/maven2";
const FABRIC: &str = "https://maven.fabricmc.net";
const MINECRAFT: &str = "https://libraries.minecraft.net";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lock {
    schema: u32,
    minecraft: String,
    groups: BTreeMap<String, Vec<String>>,
    artifacts: Vec<Artifact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact {
    coordinate: String,
    license: String,
    repository: Repository,
    sha256: Option<String>,
    #[serde(default)]
    requires: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Repository {
    Managed,
    Central,
    EngineHub,
    Fabric,
    Minecraft,
}

struct Coordinate<'a> {
    group: &'a str,
    artifact: &'a str,
    version: &'a str,
    classifier: Option<&'a str>,
}

impl<'a> Coordinate<'a> {
    fn parse(value: &'a str) -> Result<Self> {
        let mut fields = value.split(':');
        let group = fields.next().unwrap_or_default();
        let artifact = fields.next().unwrap_or_default();
        let version = fields.next().unwrap_or_default();
        let classifier = fields.next();
        let valid = |field: &str| {
            !field.is_empty()
                && field.split('.').all(|part| !part.is_empty())
                && field
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(&c))
        };
        ensure!(
            fields.next().is_none()
                && valid(group)
                && valid(artifact)
                && valid(version)
                && classifier.is_none_or(valid)
                && version.starts_with(|c: char| c.is_ascii_digit())
                && !version.ends_with('+')
                && !version.to_ascii_uppercase().contains("SNAPSHOT"),
            "expected a pinned group:artifact:version[:classifier], got {value}"
        );
        Ok(Self {
            group,
            artifact,
            version,
            classifier,
        })
    }

    fn prefix(&self) -> String {
        format!("/{}/{}/", self.group.replace('.', "/"), self.artifact)
    }

    fn path(&self) -> String {
        let classifier = self
            .classifier
            .map_or_else(String::new, |s| format!("-{s}"));
        format!(
            "{}{}/{}-{}{}.jar",
            self.prefix(),
            self.version,
            self.artifact,
            self.version,
            classifier
        )
    }

    fn key(&self) -> (&'a str, &'a str, Option<&'a str>) {
        (self.group, self.artifact, self.classifier)
    }
}

impl Artifact {
    fn download(&self, manifest: &Manifest, id: &Coordinate<'_>) -> Result<Download> {
        ensure!(
            !self.license.trim().is_empty(),
            "missing license for {}",
            self.coordinate
        );
        let path = id.path();
        let prefix = id.prefix();
        for dep in manifest.java_dependencies() {
            let Some(pin) = [CENTRAL, FABRIC, MINECRAFT, ENGINEHUB]
                .into_iter()
                .find_map(|origin| dep.0.strip_prefix(origin))
            else {
                continue;
            };
            if pin == path {
                ensure!(
                    matches!(self.repository, Repository::Managed) && self.sha256.is_none(),
                    "use the managed pin for {}",
                    self.coordinate
                );
                return Ok(dep.clone());
            }
            ensure!(
                !pin.starts_with(&prefix) || pin.starts_with(&format!("{prefix}{}/", id.version)),
                "{} conflicts with a game or Fabric dependency",
                self.coordinate
            );
        }
        let base = match self.repository {
            Repository::Central => CENTRAL,
            Repository::EngineHub => ENGINEHUB,
            Repository::Fabric => FABRIC,
            Repository::Minecraft => MINECRAFT,
            Repository::Managed => bail!("unrecognized managed artifact {}", self.coordinate),
        };
        let hash = self.sha256.as_ref().context("missing SHA-256")?;
        ensure!(
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
            "invalid SHA-256 for {}",
            self.coordinate
        );
        Ok(Download(format!("{base}{path}"), hash.clone()))
    }
}

impl Lock {
    fn resolve<'a>(&'a self, manifest: &Manifest, group: &str) -> Result<Vec<(&'a str, Download)>> {
        ensure!(
            self.schema == 1 && self.minecraft == versions()["minecraft"],
            "unsupported classpath lock schema or game version"
        );
        let mut catalog = BTreeMap::new();
        for dep in &self.artifacts {
            ensure!(
                catalog.insert(dep.coordinate.as_str(), dep).is_none(),
                "duplicate artifact {}",
                dep.coordinate
            );
        }
        let roots = self
            .groups
            .get(group)
            .with_context(|| format!("unknown classpath group {group}"))?;
        ensure!(!roots.is_empty(), "empty classpath group {group}");

        // Detect cycles without using the call stack, retain declared edge
        // order and emit shared dependencies exactly once.
        let mut todo = roots
            .iter()
            .rev()
            .map(|name| (name, false))
            .collect::<Vec<_>>();
        let mut complete = BTreeSet::new();
        let mut active = BTreeSet::new();
        let mut selected = BTreeMap::new();
        let mut result = Vec::new();
        while let Some((name, exiting)) = todo.pop() {
            if complete.contains(name) {
                continue;
            }
            if exiting {
                active.remove(name);
                complete.insert(name);
                continue;
            }
            ensure!(active.insert(name), "dependency cycle at {name}");
            let dep = catalog
                .get(name.as_str())
                .with_context(|| format!("missing locked artifact {name}"))?;
            let id = Coordinate::parse(name)?;
            if let Some(previous) = selected.insert(id.key(), name) {
                bail!("unresolved classpath conflict between {previous} and {name}");
            }
            let download = dep.download(manifest, &id)?;
            result.push((name.as_str(), download));
            todo.push((name, true));
            todo.extend(dep.requires.iter().rev().map(|name| (name, false)));
        }
        Ok(result)
    }
}

/// A compiler classpath is only self-contained when the JAR cannot add
/// implicit dependencies through a manifest entry.
pub(crate) fn checked_manifest(
    archive: &mut ZipArchive<File>,
    coordinate: &str,
) -> Result<Option<String>> {
    ensure!(
        !archive.has_duplicate_names(),
        "duplicate JAR entries in {coordinate}"
    );
    // JAR Class-Path can extend a JVM's search path behind the lock's back.
    let manifest_index = {
        let mut manifests = archive
            .file_names_raw()
            .enumerate()
            .filter(|(_, n)| n.eq_ignore_ascii_case(b"META-INF/MANIFEST.MF"));
        let manifest_index = manifests.next();
        ensure!(
            manifests.next().is_none(),
            "ambiguous manifest in {coordinate}"
        );
        manifest_index.map(|(index, _)| index)
    };
    if let Some(index) = manifest_index {
        let mut text = String::new();
        let manifest = archive.by_index(index)?;
        ensure!(
            manifest.size() <= 1024 * 1024,
            "oversized manifest in {coordinate}"
        );
        manifest.take(1024 * 1024 + 1).read_to_string(&mut text)?;
        ensure!(
            text.len() <= 1024 * 1024
                && !text.split(['\n', '\r']).any(|line| {
                    line.get(..11)
                        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("Class-Path:"))
                }),
            "unexpected manifest classpath in {coordinate}"
        );
        return Ok(Some(text));
    }
    Ok(None)
}

// A multi-release replacement inside one JAR is legal. The same binary name
// in two different dependencies makes class loading depend on path order.
pub(super) fn check_classes<'a>(
    path: &Path,
    coordinate: &'a str,
    owners: &mut BTreeMap<String, &'a str>,
    java: u32,
) -> Result<()> {
    fn multi_release(manifest: &str) -> bool {
        // JDK 25 first tests for the unbroken flag, then parses main attributes.
        // A flag confined to a named section cannot activate a replacement.
        const FLAG: &[u8] = b"Multi-Release: true";
        if !manifest
            .as_bytes()
            .windows(FLAG.len())
            .any(|part| part.eq_ignore_ascii_case(FLAG))
        {
            return false;
        }
        // JAR headers use CR, CRLF or LF. A leading space continues a value.
        let lines = manifest.replace("\r\n", "\n").replace('\r', "\n");
        let main = lines.split("\n\n").next().unwrap_or_default();
        main.replace("\n ", "")
            .lines()
            .filter_map(|line| line.split_once(": "))
            .rfind(|(name, _)| name.eq_ignore_ascii_case("Multi-Release"))
            .is_some_and(|(_, value)| value.eq_ignore_ascii_case("true"))
    }

    let mut archive = ZipArchive::new(File::open(path)?)?;
    let overlays =
        checked_manifest(&mut archive, coordinate)?.is_some_and(|text| multi_release(&text));
    for file in archive.file_names() {
        let file = file?;
        let Some(mut name) = file.strip_suffix(".class") else {
            continue;
        };
        if let Some(versioned) = name.strip_prefix("META-INF/versions/") {
            let Some((version, class)) = versioned.split_once('/') else {
                continue;
            };
            // JarFile on the managed JDK searches down to its base (8),
            // including that exact spelling even for nonstandard archives.
            if !overlays
                || !matches!(version.as_bytes().first(), Some(b'1'..=b'9'))
                || !version
                    .parse::<u32>()
                    .is_ok_and(|n| (8..=java).contains(&n))
            {
                continue;
            }
            name = class;
        }
        if name == "module-info" || name.starts_with("META-INF/") {
            continue;
        }
        if let Some(other) = owners.insert(name.to_owned(), coordinate) {
            ensure!(
                other == coordinate,
                "duplicate class {name} in {coordinate} and {other}"
            );
        }
    }
    Ok(())
}

impl Tools {
    /// Only the embedded lock may supply classes for the published mod.
    /// Recheck the in-memory bytes before interpreting any archive entries.
    pub(crate) fn bundled_inputs(&self, group: &str) -> Result<Vec<Vec<u8>>> {
        let lock: Lock =
            serde_json::from_str(include_str!("../../../../versions/26.4.1-bundled.json"))?;
        lock.resolve(&self.manifest, group)?
            .into_iter()
            .map(|(name, pin)| {
                let bytes = std::fs::read(self.download(&pin)?)?;
                ensure!(
                    super::digest(&bytes) == pin.1,
                    "changed bundled input {name}"
                );
                Ok(bytes)
            })
            .collect()
    }

    /// The caller supplies a reviewed Maven Central pin, never a mod URL.
    pub(crate) fn relocation_input(
        &self,
        coordinate: &str,
        license: &str,
        sha: &str,
    ) -> Result<Vec<u8>> {
        let dep = Artifact {
            coordinate: coordinate.into(),
            repository: Repository::Central,
            license: license.into(),
            sha256: Some(sha.into()),
            requires: Vec::new(),
        };
        let pin = dep.download(&self.manifest, &Coordinate::parse(coordinate)?)?;
        Ok(std::fs::read(self.download(&pin)?)?)
    }

    /// The final staged JAR holds authored and relocated classes. Each
    /// preceding JAR is a separate nested Fabric module.
    pub(crate) fn check_relocation(&self, cp: &[PathBuf], nested: &[PathBuf]) -> Result<()> {
        let (staged, modules) = nested.split_last().context("missing relocation archive")?;
        let java = versions()["java"].parse()?;
        let mut owners = BTreeMap::new();
        check_classes(staged, "supplied classes", &mut owners, java)?;
        for module in modules {
            check_classes(
                module,
                module.to_str().context("non-UTF8 module name")?,
                &mut owners,
                java,
            )?;
        }
        // The signed game manifest exceeds 5 MiB. Use the ZIP index for
        // managed, digest-verified classpaths without overlays. Preserve
        // strict manifest checks for staged modules and version selection.
        for path in cp {
            let name = path.to_str().context("non-UTF8 classpath")?;
            let archive = ZipArchive::new(File::open(path)?)?;
            if self.classpath_pin(path).is_none()
                || archive
                    .file_names_raw()
                    .any(|n| n.starts_with(b"META-INF/versions/"))
            {
                check_classes(path, name, &mut owners.clone(), java)?;
                continue;
            }
            for (class, source) in &owners {
                ensure!(
                    archive.index_for_name(&format!("{class}.class")).is_none(),
                    "duplicate class {class} in {source} and {name}"
                );
            }
        }
        Ok(())
    }

    pub fn locked_classpath(&self, path: &Path, group: &str) -> Result<Vec<PathBuf>> {
        let lock: Lock = serde_json::from_reader(File::open(path)?)
            .with_context(|| format!("reading classpath lock {}", path.display()))?;
        let java = versions()["java"].parse()?;
        let mut owners = BTreeMap::new();
        let mut paths = Vec::new();
        for (name, dependency) in lock.resolve(&self.manifest, group)? {
            let jar = self.download(&dependency)?;
            check_classes(&jar, name, &mut owners, java)?;
            paths.push(jar);
        }
        Ok(paths)
    }
}
