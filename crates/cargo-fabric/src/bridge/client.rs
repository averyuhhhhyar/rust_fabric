//! Only compile the client helpers selected by the linked native module.
use super::{Mod, Plan, hooks};
use anyhow::{Result, ensure};
use cafebabe::{MethodAccessFlags as Method, ParseOptions};
use std::{fs::File, io::Read, path::Path, process::Command};
use zip::ZipArchive;

/// One selection drives javac inputs, mixin registration and JAR inspection.
pub(super) fn adapters(m: &Mod) -> impl Iterator<Item = (&'static str, &'static str, bool)> {
    macro_rules! template {
        ($name:literal, $prefix:literal, $enabled:expr) => {
            (
                concat!($prefix, $name),
                include_str!(concat!(
                    "../../../../java/bridge/client/",
                    $name,
                    ".java.in"
                )),
                $enabled,
            )
        };
    }
    let c = m.client;
    [
        template!("ClientHooks", "", c.any()),
        template!("ClientLifecycle", "mixin.", c.lifecycle()),
        template!("ClientOptions", "mixin.", c.options),
        template!("OptionsPage", "", c.options),
        template!("Startup", "", c.startup),
        template!("DirtySections", "mixin.", c.sections),
        template!("DirtyLight", "mixin.", c.light),
        template!("SectionStream", "", c.sections),
    ]
    .into_iter()
}

fn materialize(m: &Mod, template: &str) -> String {
    let c = m.client;
    super::selected(template, |name| match name {
        "ui" => c.options || c.startup,
        "options" => c.options,
        "startup" => c.startup,
        "sections" => c.sections,
        "light" => c.light,
        "lifecycle" => c.lifecycle(),
        "vulkan" => m.vulkan,
        _ => panic!("unknown client template key {name}"),
    })
    .replace("@PACKAGE@", &m.namespace)
    .replace("@ID@", &m.id)
    .replace("@UNIQUE@", &m.id.replace('_', "_1").replace('-', "_0"))
}

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    for (name, template, enabled) in adapters(m) {
        if enabled {
            hooks::source(
                tmp,
                &format!("{}.{name}", m.namespace),
                &materialize(m, template),
                javac,
            )?;
        }
    }
    if plan.includes("client.nearby_blocks") {
        hooks::source(
            tmp,
            &format!("{}.ClientSections", m.namespace),
            include_str!("../../../../java/bridge/client/ClientSections.java.in"),
            javac,
        )?;
    }
    Ok(())
}

pub(super) fn inspect(
    archive: &mut ZipArchive<File>,
    m: &Mod,
    prefix: &str,
    plan: &Plan,
) -> Result<()> {
    for (name, _, enabled) in adapters(m) {
        let path = format!("{prefix}/{}.class", name.replace('.', "/"));
        ensure!(
            archive.index_for_name(&path).is_some() == enabled,
            "unexpected or missing {path}"
        );
    }
    let class = format!("{prefix}/ClientSections");
    let path = format!("{class}.class");
    let required = plan.includes("client.nearby_blocks");
    ensure!(
        archive.index_for_name(&path).is_some() == required,
        "unexpected or missing {path}"
    );
    if required {
        let mut bytes = Vec::new();
        archive.by_name(&path)?.read_to_end(&mut bytes)?;
        let adapter = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )?;
        ensure!(
            *adapter.this_class == class
                && adapter.methods.iter().any(|m| {
                    *m.name == *"readBox"
                        && m.descriptor.to_string() == "(Lnet/minecraft/client/Minecraft;I)[I"
                        && m.access_flags.contains(Method::STATIC)
                        && !m.access_flags.intersects(Method::NATIVE | Method::PRIVATE)
                }),
            "incorrect ClientSections.readBox signature"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lit_streams_install_the_light_hook_and_read_planes() -> Result<()> {
        let mut module: Mod = serde_json::from_value(serde_json::json!({
            "package": "sample", "id": "sample", "class": "Sample",
            "namespace": "dev.example", "symbol": "sample_initialize"
        }))?;
        assert!(!adapters(&module).any(|(_, _, enabled)| enabled));
        module.client.sections = true;
        for lit in [false, true] {
            module.client.light = lit;
            let sources: std::collections::BTreeMap<_, _> = adapters(&module)
                .filter(|(_, _, enabled)| *enabled)
                .map(|(name, text, _)| (name, materialize(&module, text)))
                .collect();
            assert!(sources.contains_key("mixin.DirtySections"));
            assert_eq!(sources.contains_key("mixin.DirtyLight"), lit);
            let stream = &sources["SectionStream"];
            for fragment in ["DataLayer", "getLightEngine", "LightLayer", "refreshLight"] {
                assert_eq!(stream.contains(fragment), lit, "{fragment}");
            }
            assert!(!stream.contains("// @if"));
            assert_eq!(stream.matches("ClientApi.publish(").count(), 1);
        }
        Ok(())
    }
}
