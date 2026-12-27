//! Reuse verified classes from this variant or its single-host counterpart.
//! No mutable class directory, external compiler or ambient Java flags can
//! participate. Only native resource paths affect the generated Java source.
use super::{hooks, jar, run};
use crate::tools::{Tools, checked_manifest, digest, file_hash};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(super) struct Compiled {
    pub classes: BTreeMap<String, Cow<'static, [u8]>>,
    pub previous: Option<jar::Verified>,
    pub source_hash: Option<String>,
}

pub(super) const AUTHOR_INPUTS: &str = ".author-inputs";

const BYTECODE: &str = ".author-classes.jar";

/// Snapshot the supplied class files once. javac, mixin validation, the key
/// and the final mod all see these bytes even if a producer rebuilds in place.
/// Stored entries avoid an unnecessary compression pass over the classpath.
pub(super) fn stage_classes(tmp: &Path, files: &jar::Files<'_>) -> Result<PathBuf> {
    let path = tmp.join(BYTECODE);
    let mut zip = ZipWriter::new(fs::File::create_new(&path)?);
    let options = SimpleFileOptions::default()
        .last_modified_time(zip::DateTime::default())
        .compression_method(CompressionMethod::Stored);
    for (key, bytes) in files.iter().filter(|(name, _)| name.ends_with(".class")) {
        zip.start_file(key.as_str(), options)?;
        zip.write_all(bytes)?;
    }
    zip.finish()?;
    Ok(path)
}

/// Only our own staging area qualifies. A JAR manifest can silently add
/// dependencies beyond the explicitly ordered classpath.
fn staged_pin(tmp: &Path, path: &Path) -> Result<String> {
    let relative = path.strip_prefix(tmp)?;
    ensure!(
        relative == Path::new(BYTECODE) || relative.parent() == Some(Path::new("META-INF/jars")),
        "external classpath"
    );
    let name = relative
        .to_str()
        .context("non-UTF8 classpath")?
        .replace('\\', "/");
    let mut archive = ZipArchive::new(fs::File::open(path)?)?;
    checked_manifest(&mut archive, &name)?;
    ensure!(
        !archive
            .file_names_raw()
            .any(|n| n.eq_ignore_ascii_case(b"META-INF/INDEX.LIST")),
        "indexed classpath"
    );
    Ok(format!("staged:{name}:{}", file_hash(path)?))
}

pub(super) struct Inputs {
    pub fingerprint: Option<String>,
    compiler: Command,
    dir: PathBuf,
    generated: BTreeMap<String, Vec<u8>>,
}

pub(super) fn clean_environment() -> bool {
    [
        "RUST_FABRIC_JDK",
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
    ]
    .iter()
    .all(|key| env::var_os(key).is_none())
}

impl Inputs {
    /// Preserve argument order, including classpath precedence. Normalize only
    /// our random scratch directory. The flags and source bytes passed to javac
    /// come from this invocation, even when an earlier output can be reused.
    pub fn collect(tools: &Tools, cmd: Command, tmp: &Path, cp: &[PathBuf]) -> Result<Self> {
        Self::from_command(tools, cmd, tmp, cp, clean_environment())
    }

    fn from_command(
        tools: &Tools,
        cmd: Command,
        tmp: &Path,
        cp: &[PathBuf],
        managed: bool,
    ) -> Result<Self> {
        let mut generated = BTreeMap::new();
        let mut arguments = Vec::new();
        let mut cacheable = managed;
        let mut has_classpath = false;
        let mut args = cmd.get_args();
        while let Some(arg) = args.next() {
            if arg == "-d" {
                ensure!(
                    args.next() == Some(tmp.join("classes").as_os_str()),
                    "unexpected javac destination"
                );
                arguments.push("-d".to_owned());
            } else if arg == "-classpath" {
                ensure!(
                    args.next() == Some(env::join_paths(cp)?.as_os_str()),
                    "unexpected javac classpath"
                );
                has_classpath = !cp.is_empty();
                arguments.push("-classpath".to_owned());
                for path in cp {
                    if let Some(pin) = tools.classpath_pin(path) {
                        arguments.push(format!("jar:{pin}"));
                    } else if let Ok(pin) = staged_pin(tmp, path) {
                        arguments.push(pin);
                    } else {
                        cacheable = false;
                    }
                }
            } else if let Ok(relative) = Path::new(arg).strip_prefix(tmp) {
                let name = relative.to_str().context("non-UTF8 source path")?;
                ensure!(name.ends_with(".java"), "unexpected javac input {name}");
                let bytes = fs::read(arg)?;
                if relative.starts_with(AUTHOR_INPUTS) {
                    // javac checks the actual basename. On Unix a backslash is
                    // part of that name. Exclude older, slash-normalized keys.
                    arguments.push(format!("author:{name}:{}", digest(&bytes)));
                } else {
                    let name = name.replace('\\', "/");
                    arguments.push(format!("source:{name}:{}", digest(&bytes)));
                    ensure!(
                        generated.insert(name, bytes).is_none(),
                        "duplicate Java input"
                    );
                }
            } else {
                let flag = arg.to_str().context("non-UTF8 javac flag")?;
                // A new source producer must snapshot its input before reuse.
                if flag.ends_with(".java") || flag.starts_with('@') {
                    cacheable = false;
                }
                arguments.push(format!("arg:{flag}"));
            }
        }
        let fingerprint = if cacheable && has_classpath {
            // Invalidate classes compiled before selected installed JDK
            // inputs were verified. Keep unrelated hosts on the old policy.
            // TODO(platform): Bump Windows and macOS keys when their JDK
            // pins and file identity checks provide equivalent validation.
            let policy = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
                "rust-fabric/javac/v2-linux-verified"
            } else {
                "rust-fabric/javac/v1"
            };
            let key = (policy, tools.jdk_pin()?, arguments);
            Some(digest(&serde_json::to_vec(&key)?))
        } else {
            None
        };
        Ok(Self {
            fingerprint,
            generated,
            compiler: cmd,
            dir: tmp.join("classes"),
        })
    }

    /// The ZIP is a diagnostic sidecar only. It contains generated files,
    /// never user-supplied Java, runtime classes or downloaded dependencies.
    pub fn archive(&self) -> Result<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default()
            .last_modified_time(zip::DateTime::default())
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in &self.generated {
            zip.start_file(name.as_str(), options)?;
            zip.write_all(bytes)?;
        }
        Ok(zip.finish()?.into_inner())
    }

    /// The source archive is diagnostic. Regenerate it on a cache miss
    /// or if removed or damaged, without forcing a javac invocation.
    pub fn stage_archive(
        &self,
        pending: &mut super::publication::Pending,
        path: &Path,
        previous: Option<String>,
    ) -> Result<String> {
        if let Some(hash) = previous
            && !path.is_symlink()
            && path.is_file()
            && file_hash(path).is_ok_and(|actual| actual == hash)
        {
            return Ok(hash);
        }
        let bytes = self.archive()?;
        pending.write(path, &bytes)?;
        Ok(digest(&bytes))
    }

    pub fn compile(
        &mut self,
        output: &Path,
        supplied: &jar::Files<'_>,
        variant: Option<Variant<'_>>,
    ) -> Result<Compiled> {
        let mut repack = None;
        if let Some(key) = &self.fingerprint {
            match previous(output, key, supplied, None) {
                Ok(Reuse::Adapters(classes)) => {
                    eprintln!("Reusing verified Java adapters");
                    return Ok(classes);
                }
                Ok(Reuse::Members(hash)) => repack = Some(hash),
                Err(_) => {}
            }
            // No nested publication lock. A racing sibling is a cache miss
            // unless its receipt verifies the exact JAR snapshot we read.
            if let Some(variant) = variant
                && let Some((peer, dev)) = variant.sibling(output)
                && let Ok(Reuse::Adapters(classes)) =
                    previous(&peer, key, supplied, Some((variant.platform, dev)))
            {
                eprintln!("Reusing verified Java adapters from {}", peer.display());
                return Ok(classes);
            }
        }
        run(&mut self.compiler)?;
        let mut files = BTreeMap::new();
        hooks::classes(&self.dir, &self.dir, &mut files)?;
        // A source change invalidates every old compiler output. Only after
        // javac succeeds, offer the old archive to jar::stage, which compares
        // members against the new file set before copying compressed bytes.
        Ok(Compiled {
            classes: files,
            previous: repack.and_then(|hash| bounded_jar(output, &hash).ok()),
            source_hash: None,
        })
    }
}

/// A single host build can try exactly one peer. The caller passes the
/// validated suffix, never a suffix inferred from an artifact or version.
pub(super) struct Variant<'a> {
    pub platform: &'a str,
    pub suffix: &'a str,
}

impl Variant<'_> {
    fn sibling(&self, output: &Path) -> Option<(PathBuf, bool)> {
        if self.platform != crate::tools::platform() {
            return None;
        }
        let target = self.suffix.strip_prefix('-')?;
        let peer = if target == "dev" {
            self.platform
        } else if target == self.platform {
            "dev"
        } else {
            return None;
        };
        let base = output
            .file_name()?
            .to_str()?
            .strip_suffix(".jar")?
            .strip_suffix(self.suffix)?;
        Some((
            output.with_file_name(format!("{base}-{peer}.jar")),
            peer == "dev",
        ))
    }
}

pub(super) fn generated_classes(classes: &jar::Files<'_>) -> BTreeSet<String> {
    classes
        .keys()
        .filter_map(|path| path.strip_suffix(".class"))
        .map(|class| class.replace('/', "."))
        .collect()
}

// Sibling and post-javac reuse are optional. Cap extra reads on large mods.
fn bounded_read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    let len = file.metadata()?.len();
    ensure!(len <= limit, "large sibling artifact");
    let mut bytes = Vec::with_capacity(len as usize);
    file.take(len + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 == len, "sibling artifact changed");
    Ok(bytes)
}

fn bounded_jar(path: &Path, expected: &str) -> Result<jar::Verified> {
    ensure!(path.symlink_metadata()?.is_file(), "external JAR");
    jar::Verified::from_bytes(bounded_read(path, 64 * 1024 * 1024)?, expected)
}

enum Reuse {
    Adapters(Compiled),
    Members(String),
}

/// Only a matching compiler fingerprint permits extraction of classes.
/// Otherwise defer verifying the destination archive until after javac.
/// Never extract paths from an existing archive to the local filesystem.
fn previous(
    output: &Path,
    key: &str,
    supplied: &jar::Files<'_>,
    sibling: Option<(&str, bool)>,
) -> Result<Reuse> {
    let report = output.with_extension("bindings.json");
    ensure!(
        output.symlink_metadata()?.is_file() && report.symlink_metadata()?.is_file(),
        "external output"
    );
    let receipt: Value = if sibling.is_some() {
        serde_json::from_slice(&bounded_read(&report, 4 * 1024 * 1024)?)?
    } else {
        serde_json::from_slice(&fs::read(report)?)?
    };
    let expected = receipt["jar_sha256"]
        .as_str()
        .context("missing JAR checksum")?;
    let prior_key = receipt["javac_sha256"]
        .as_str()
        .context("missing javac key")?;
    if prior_key != key {
        ensure!(
            sibling.is_none() && expected.len() == 64 && prior_key.len() == 64,
            "not a candidate for member reuse"
        );
        return Ok(Reuse::Members(expected.to_owned()));
    }
    let mut previous = if let Some((platform, dev)) = sibling {
        let profile = if dev { "dev" } else { "release" };
        ensure!(
            receipt["platforms"] == serde_json::json!([platform])
                && receipt["compilation"]["native_cpu"] == dev
                && receipt["compilation"]["profile"] == profile,
            "unexpected sibling variant"
        );
        bounded_jar(output, expected)?
    } else {
        jar::Verified::load(output, expected)?
    };
    let mut budget = 32_u64 * 1024 * 1024;
    let jar = &mut previous.archive;
    let mut classes = BTreeMap::new();
    for index in 0..jar.len() {
        let mut file = jar.by_index(index)?;
        let name = file.name()?.into_owned();
        // Supplied bytecode is already present in the current snapshot. It
        // is not compiler output and must not appear in generated_classes.
        if name.ends_with(".class") && !supplied.contains_key(&name) {
            let mut bytes = Vec::new();
            if sibling.is_some() {
                file.take(budget + 1).read_to_end(&mut bytes)?;
                budget = budget
                    .checked_sub(bytes.len() as u64)
                    .context("large sibling classes")?;
            } else {
                file.read_to_end(&mut bytes)?;
            }
            hooks::insert_class(name, bytes, &mut classes)?;
        }
    }
    ensure!(!classes.is_empty(), "missing adapters");
    if sibling.is_some() {
        ensure!(
            receipt["generated_classes"] == serde_json::to_value(generated_classes(&classes))?,
            "unexpected sibling classes"
        );
        // Never treat the sibling JAR or source archive as this destination.
        return Ok(Reuse::Adapters(Compiled {
            classes,
            previous: None,
            source_hash: None,
        }));
    }
    Ok(Reuse::Adapters(Compiled {
        classes,
        previous: Some(previous),
        source_hash: receipt["sources"]["sha256"].as_str().map(str::to_owned),
    }))
}

#[cfg(test)]
mod tests;
