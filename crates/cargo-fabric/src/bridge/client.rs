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
        template!("ClientHooks", "", c.needs_hooks()),
        template!("ClientLifecycle", "mixin.", c.lifecycle()),
        template!("ClientOptions", "mixin.", c.options),
        template!("OptionsPage", "", c.options),
        template!("Startup", "", c.startup),
        template!("DirtySections", "mixin.", c.sections || c.neighborhood),
        template!("DirtyLight", "mixin.", c.light || c.neighborhood),
        template!("DirtyWorld", "mixin.", c.neighborhood),
        template!("SectionNeighborhood", "", c.neighborhood),
        template!("SectionRevisions", "", c.neighborhood),
        template!("SectionStream", "", c.sections),
        template!("LeafCoverage", "", c.leaf_coverage),
    ]
    .into_iter()
}

/// Graphics mixin members need one Java-safe name on both sides of
/// accessor calls. Resource keys and labels still use the raw Fabric ID.
pub(super) fn names(m: &Mod, source: &str) -> String {
    let mut source = source.replace("@PACKAGE@", &m.namespace);
    if source.contains("@ID@") {
        source = source.replace("@ID@", &m.id);
    }
    if source.contains("@UNIQUE@") {
        // Match the last segment emitted by #[fabric::init]. Escape the
        // underscore first so foo-bar, foo_bar and foo_0bar stay distinct.
        let unique = m.id.replace('_', "_1").replace('-', "_0");
        source = source.replace("@UNIQUE@", &unique);
    }
    source
}

fn materialize(m: &Mod, template: &str) -> String {
    let c = m.client;
    let body = super::selected(template, |name| match name {
        "ui" => c.options || c.startup,
        "options" => c.options,
        "startup" => c.startup,
        "sections" => c.sections,
        "neighborhood" => c.neighborhood,
        "light" => c.light,
        "leaf_coverage" => c.leaf_coverage,
        "lifecycle" => c.lifecycle(),
        "vulkan" => m.vulkan,
        _ => panic!("unknown client template key {name}"),
    });
    names(m, &body)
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
    if plan.includes("client.sound.play.v1") {
        hooks::source(
            tmp,
            &format!("{}.ClientSound", m.namespace),
            include_str!("../../../../java/bridge/client/ClientSound.java.in"),
            javac,
        )?;
    }
    if plan.includes("client.keys") {
        ensure!(
            m.flags & 2 != 0,
            "key mappings require a ClientModInitializer"
        );
        hooks::source(
            tmp,
            &format!("{}.ClientKeys", m.namespace),
            &super::selected(
                include_str!("../../../../java/bridge/client/ClientKeys.java.in"),
                |key| plan.includes(key),
            )
            .replace("@ID@", &m.id),
            javac,
        )?;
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
    inspect_helper(
        archive,
        &format!("{prefix}/ClientSound"),
        plan.includes("client.sound.play.v1"),
        &[(
            "play",
            "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;FF)I",
        )],
    )?;
    inspect_helper(
        archive,
        &format!("{prefix}/ClientKeys"),
        plan.includes("client.keys"),
        &[("install", "()V"), ("query", "(Ljava/lang/Object;III)Z")],
    )?;
    inspect_helper(
        archive,
        &format!("{prefix}/ClientSections"),
        plan.includes("client.nearby_blocks"),
        &[("readBox", "(Lnet/minecraft/client/Minecraft;I)[I")],
    )
}

fn inspect_helper(
    archive: &mut ZipArchive<File>,
    class: &str,
    required: bool,
    methods: &[(&str, &str)],
) -> Result<()> {
    let path = format!("{class}.class");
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
        for &(name, descriptor) in methods {
            ensure!(
                *adapter.this_class == *class
                    && adapter.methods.iter().any(|m| {
                        *m.name == *name
                            && m.descriptor.to_string() == descriptor
                            && m.access_flags.contains(Method::STATIC)
                            && !m.access_flags.intersects(Method::NATIVE | Method::PRIVATE)
                    }),
                "incorrect {}.{name} signature",
                class.rsplit('/').next().unwrap_or(class)
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_sound_is_independent_of_the_common_registry() -> Result<()> {
        use fabric_codegen::usage::{Mode, Selection};
        let module: Mod = serde_json::from_value(
            serde_json::json!({"package":"sample","id":"sample","class":"Sample",
            "namespace":"dev.example","symbol":"sample_initialize","flags":3}),
        )?;
        for key in ["content.sound", "client.sound.play.v1"] {
            let mut selected = Selection::new(Mode::Selected, Default::default());
            selected.calls.insert(key.into());
            let plan = selected.plan()?;
            let tmp = tempfile::tempdir()?;
            let mut cmd = Command::new("javac");
            compile(&module, &plan, tmp.path(), &mut cmd)?;
            let client = key.starts_with("client.");
            assert_eq!(
                tmp.path().join("dev/example/ClientSound.java").exists(),
                client
            );
            assert_eq!(super::super::game_data(&plan).contains("playSound"), client);
            assert_eq!(cmd.get_args().count(), usize::from(client));
        }
        Ok(())
    }

    #[test]
    fn keys_install_only_on_a_linked_client_entrypoint() -> Result<()> {
        use fabric_codegen::usage::{Mode, Selection};

        let mut module: Mod = serde_json::from_value(serde_json::json!({
            "package":"sample", "id":"sample", "class":"Sample",
            "namespace":"dev.example", "symbol":"sample_initialize"
        }))?;
        for mode in [Mode::Selected, Mode::Full] {
            let mut selection = Selection::new(mode, Default::default());
            let plain = selection.plan()?;
            assert!(!super::super::game_data(&plain).contains("queryKey"));
            selection.calls.insert("client.keys".into());
            let keys = selection.plan()?;
            let tmp = tempfile::tempdir()?;
            // Each plan is a separate package. Full mode can also emit
            // ClientSections, which must never collide across test cases.
            let render = |m: &Mod, plan: &Plan, case: &str| -> Result<_> {
                let root = tmp.path().join(case);
                compile(m, plan, &root, &mut Command::new("javac"))?;
                Ok(root.join("dev/example/ClientKeys.java"))
            };
            module.flags = 1;
            let error = render(&module, &keys, "server").unwrap_err();
            assert!(error.to_string().contains("ClientModInitializer"));
            module.flags = 3;
            assert!(!render(&module, &plain, "plain")?.exists());
            let helper = render(&module, &keys, "keys")?;
            assert!(!std::fs::read_to_string(helper)?.contains("consumeClick()"));
            selection
                .calls
                .insert("client.keys.consume_click.v1".into());
            let clicks = selection.plan()?;
            let source = std::fs::read_to_string(render(&module, &clicks, "clicks")?)?;
            assert!(source.contains("key.consumeClick()"));
            assert!(!source.contains("// @if"));
            assert!(super::super::game_data(&keys).contains("queryKey"));
            assert!(!hooks::mixins(&module));
        }
        Ok(())
    }

    #[test]
    fn ordinary_streams_do_not_read_block_models() -> Result<()> {
        let mut module: Mod = serde_json::from_value(serde_json::json!({
            "package": "sample", "id": "sample", "class": "Sample",
            "namespace": "dev.example", "symbol": "sample_initialize"
        }))?;
        module.client.sections = true;
        for enabled in [false, true] {
            module.client.leaf_coverage = enabled;
            let sources: std::collections::BTreeMap<_, _> = adapters(&module)
                .filter(|(_, _, selected)| *selected)
                .map(|(name, text, _)| (name, materialize(&module, text)))
                .collect();
            assert_eq!(sources.contains_key("LeafCoverage"), enabled);
            let stream = &sources["SectionStream"];
            assert_eq!(stream.contains("LeafCoverage"), enabled);
            assert!(!stream.contains("// @if"));
            assert_eq!(stream.matches("ClientApi.publish(").count(), 1);
            if enabled {
                assert!(sources["LeafCoverage"].contains("isTransparent("));
            }
        }
        Ok(())
    }

    #[test]
    fn on_demand_reader_omits_polling_and_reuses_hooks_with_a_stream() -> Result<()> {
        let mut m: Mod = serde_json::from_value(serde_json::json!({
            "package": "sample", "id": "sample", "class": "Sample",
            "namespace": "dev.example", "symbol": "sample_initialize"
        }))?;
        m.client.neighborhood = true;
        for (streaming, light) in [(false, false), (true, false), (true, true)] {
            m.client.sections = streaming;
            m.client.light = light;
            let sources: std::collections::BTreeMap<_, _> = adapters(&m)
                .filter(|(_, _, enabled)| *enabled)
                .map(|(name, text, _)| (name, materialize(&m, text)))
                .collect();
            for class in ["SectionStream", "mixin.ClientLifecycle", "ClientHooks"] {
                assert_eq!(sources.contains_key(class), streaming);
            }
            for mixin in [
                "mixin.DirtySections",
                "mixin.DirtyLight",
                "mixin.DirtyWorld",
            ] {
                let code = &sources[mixin];
                let referenced = match mixin {
                    "mixin.DirtySections" => streaming,
                    "mixin.DirtyLight" => light,
                    _ => false,
                };
                assert_eq!(code.contains("SectionStream"), referenced, "{mixin}");
                assert!(code.contains("SectionNeighborhood"));
                assert!(!code.contains("// @if"));
            }
            for helper in ["SectionRevisions", "SectionNeighborhood"] {
                assert!(sources.contains_key(helper));
            }
        }
        Ok(())
    }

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

    #[test]
    fn netty_is_only_needed_for_buffer_consumers() -> Result<()> {
        use crate::bridge::needs_netty;
        use fabric_codegen::usage::{Mode, Selection};

        for mode in [Mode::Selected, Mode::Full] {
            for (roots, expected) in [
                (&[][..], false),
                (&["server.commands"], false),
                (&["client.light"], false),
                (&["server.play"], true),
                (&["client.neighborhood"], true),
                (
                    &["client.neighborhood", "client.light", "server.play"],
                    true,
                ),
            ] {
                let plan =
                    Selection::new(mode, roots.iter().map(|s| (*s).to_owned()).collect()).plan()?;
                assert_eq!(needs_netty(&plan), expected, "{mode:?} {roots:?}");
            }
        }
        Ok(())
    }

    #[test]
    #[ignore = "requires cached managed JDK, game, Mixin and Netty libraries"]
    fn checked_neighborhood_adapters() -> Result<()> {
        use crate::{
            bridge::prepare_java,
            native::{Library, Project},
            tools::{self, Tools},
        };
        use fabric_codegen::usage::{Mode, Selection};
        use serde_json::json;

        let tools = Tools::new(true)?;
        let tmp = tempfile::tempdir()?;
        let mut package = Project::find(Some("adapters-fixture"), None)?.package;
        package.metadata = json!({"fabric":{}});
        let plan =
            Selection::new(Mode::Selected, ["client.neighborhood".to_owned()].into()).plan()?;
        let mut module: Mod = serde_json::from_value(json!({
            "package":"sample","id":"sample","class":"Sample",
            "namespace":"dev.example","symbol":"sample_initialize"
        }))?;
        module.flags = 2;
        module.client.neighborhood = plan.includes("client.neighborhood");
        // The bridge only needs a host filename to emit its load switch.
        // Exercise javac without linking, loading or launching the mod.
        let host = Library {
            platform: tools::platform(),
            compilation: None,
            metadata: module.clone(),
            bytes: Vec::new(),
        };
        let (mut java, provided) = prepare_java(
            &tools,
            &package,
            &module,
            &[host],
            tmp.path(),
            &plan,
            vec![],
        )?;
        let result = java.compile(&tmp.path().join("test.jar"), &Default::default(), None)?;
        assert_eq!(provided.paths.len(), 2);
        provided.check_output(result.classes.keys())?;
        for name in [
            "io/netty/buffer/ByteBuf.class",
            "io/netty/util/ReferenceCounted.class",
        ] {
            assert!(
                provided.check_output([name.to_owned()].iter()).is_err(),
                "{name}"
            );
        }
        for class in [
            "SectionRead",
            "SectionRevisions",
            "SectionNeighborhood",
            "mixin/DirtyLight",
            "mixin/DirtySections",
            "mixin/DirtyWorld",
        ] {
            assert!(
                result
                    .classes
                    .contains_key(&format!("dev/example/{class}.class")),
                "{class}"
            );
        }
        assert!(
            !result
                .classes
                .contains_key("dev/example/SectionStream.class")
        );
        Ok(())
    }
}
