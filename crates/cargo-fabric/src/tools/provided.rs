//! Opt-in javac dependencies, including game libraries and compile-only annotations.
//! Each versioned group pins its complete additional compile classpath.

use super::{Download, Manifest, Tools, dependencies::check_classes, versions};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Default)]
pub(crate) struct Provided {
    pub(crate) paths: Vec<PathBuf>,
    classes: BTreeSet<String>,
}

impl Manifest {
    // A project with custom Java sources may already have opted into
    // the same compile-only group. Load and inspect each artifact once.
    fn add_group<'a>(&'a self, name: &str, downloads: &mut Vec<&'a Download>) -> Result<()> {
        let pins = self
            .provided
            .get(name)
            .with_context(|| format!("missing {name} group"))?;
        ensure!(!pins.is_empty(), "empty {name} group");
        for pin in pins {
            if !downloads.iter().any(|entry| entry.1 == pin.1) {
                downloads.push(pin);
            }
        }
        Ok(())
    }

    fn select_provided(&self, settings: &Value, sources: bool) -> Result<Vec<&Download>> {
        let Some(selection) = settings.get("java-provided") else {
            return Ok(Vec::new());
        };
        ensure!(sources, "java-provided requires java-sources");
        let names = selection
            .as_array()
            .context("java-provided must be an array of names")?;
        ensure!(!names.is_empty(), "empty java-provided selection");
        let mut groups = BTreeSet::new();
        let mut pins = BTreeSet::new();
        let mut result = Vec::new();
        for entry in names {
            let name = entry
                .as_str()
                .context("expected a java-provided library name")?;
            ensure!(
                groups.insert(name),
                "duplicate java-provided library {name}"
            );
            let downloads = self
                .provided
                .get(name)
                .with_context(|| format!("unknown java-provided library {name}"))?;
            for dep in downloads {
                if pins.insert(&dep.1) {
                    result.push(dep);
                }
            }
        }
        Ok(result)
    }
}

impl Tools {
    pub(crate) fn java_provided(
        &self,
        settings: &Value,
        sources: bool,
        netty: bool,
        groups: &[&str],
        nested: &[PathBuf],
    ) -> Result<Provided> {
        let mut downloads = self.manifest.select_provided(settings, sources)?;
        for name in groups {
            self.manifest.add_group(name, &mut downloads)?;
        }
        if netty {
            downloads.extend(&self.manifest.play);
        }
        if downloads.is_empty() {
            return Ok(Provided::default());
        }
        let paths = downloads
            .into_iter()
            .map(|dep| self.download(dep))
            .collect::<Result<Vec<_>>>()?;
        Provided::inspect(paths, nested)
    }
}

impl Provided {
    fn inspect(paths: Vec<PathBuf>, nested: &[PathBuf]) -> Result<Self> {
        let java = versions()["java"].parse()?;
        let mut owners = BTreeMap::new();
        for path in &paths {
            check_classes(
                path,
                path.to_str().context("non-UTF8 dependency path")?,
                &mut owners,
                java,
            )?;
        }
        let classes = owners.keys().cloned().collect();
        for path in nested {
            check_classes(
                path,
                path.to_str().context("non-UTF8 nested JAR path")?,
                &mut owners,
                java,
            )?;
        }
        Ok(Self { paths, classes })
    }

    /// Check both newly compiled and reused classes, plus java-classes inputs.
    pub(crate) fn check_output<'a>(&self, names: impl Iterator<Item = &'a String>) -> Result<()> {
        if self.classes.is_empty() {
            return Ok(());
        }
        for path in names {
            let Some(class) = path.strip_suffix(".class") else {
                continue;
            };
            let class = class
                .strip_prefix("META-INF/versions/")
                .and_then(|path| path.split_once('/'))
                .map_or(class, |(_, name)| name);
            ensure!(
                !self.classes.contains(class),
                "mod shadows Minecraft-provided class {class}"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
