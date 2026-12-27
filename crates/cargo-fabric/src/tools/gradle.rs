//! Check the launch scripts, direct JVM entry points and startup JARs on
//! every Gradle resolution. The complete distribution is pinned on download.
#[cfg(test)]
mod tests;

use super::{Tools, file_hash, staging, versions};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeMap, io, path::Path};

const PINS: &str = include_str!("../../../../versions/26.4.1-gradle.json");

#[derive(Deserialize)]
pub(super) struct Inputs {
    archive: String,
    inputs: BTreeMap<String, String>,
}

impl Inputs {
    pub(super) fn pinned(tools: &Tools) -> Result<Self> {
        let pins: Self = serde_json::from_str(PINS)?;
        ensure!(
            pins.archive == tools.manifest.gradle.1 && pins.complete(versions()["gradle"]),
            "update Gradle launch inputs with scripts/verify-gradle-inputs.py"
        );
        Ok(pins)
    }

    fn complete(&self, version: &str) -> bool {
        fn valid(pin: &str) -> bool {
            pin.len() == 64
                && pin
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }
        let required = [
            "bin/gradle".to_owned(),
            "bin/gradle.bat".to_owned(),
            format!("lib/agents/gradle-instrumentation-agent-{version}.jar"),
            format!("lib/gradle-cli-{version}.jar"),
            format!("lib/gradle-daemon-main-{version}.jar"),
            format!("lib/gradle-gradle-cli-main-{version}.jar"),
            format!("lib/gradle-launcher-{version}.jar"),
        ];
        valid(&self.archive)
            && self.inputs.len() == required.len()
            && required
                .iter()
                .all(|name| self.inputs.get(name).is_some_and(|pin| valid(pin)))
    }

    pub(super) fn matches(&self, dir: &Path) -> Result<bool> {
        let names = self.inputs.keys().map(String::as_str).collect::<Vec<_>>();
        if !staging::ready(dir, &names)? {
            return Ok(false);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let shell = dir.join("bin/gradle").symlink_metadata()?;
            if shell.permissions().mode() & 0o111 == 0 {
                return Ok(false);
            }
        }
        for (name, pin) in &self.inputs {
            if file_hash(&dir.join(name))? != *pin {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

pub(super) fn verify(tools: &Tools) -> Result<bool> {
    let pins = Inputs::pinned(tools)?;
    let dir = tools.root.join(format!("gradle-{}", &pins.archive[..16]));
    match dir.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
        Ok(_) => {}
    }
    ensure!(
        pins.matches(&dir)?,
        "invalid managed Gradle launch inputs at {}",
        dir.display()
    );
    Ok(true)
}
