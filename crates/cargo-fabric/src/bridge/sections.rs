//! Read-only section access shared by packed rendering data and clipped volumes.
use super::{Mod, Plan, hooks, selected};
use anyhow::{Result, ensure};
use cafebabe::{MethodAccessFlags as Method, ParseOptions};
use std::{fs::File, io::Read, path::Path, process::Command};
use zip::ZipArchive;

fn template(plan: &Plan) -> String {
    selected(
        include_str!("../../../../java/bridge/SectionRead.java.in"),
        |key| match key {
            "section.cells" => plan.includes("section.clip") || plan.includes("section.stream"),
            "section.clip" | "section.stream" | "section.light" => plan.includes(key),
            _ => panic!("unknown section helper {key}"),
        },
    )
}

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    if plan.includes("section.read") {
        hooks::source(
            tmp,
            &format!("{}.SectionRead", m.namespace),
            &template(plan),
            javac,
        )?;
    }
    Ok(())
}

pub(super) fn inspect(archive: &mut ZipArchive<File>, prefix: &str, plan: &Plan) -> Result<()> {
    let class = format!("{prefix}/SectionRead");
    let path = format!("{class}.class");
    let required = plan.includes("section.read");
    let stream = plan.includes("section.stream");
    ensure!(
        archive.index_for_name(&path).is_some() == required
            && archive
                .index_for_name(&format!("{class}$Observer.class"))
                .is_some()
                == stream,
        "unexpected or missing section reader for {prefix}"
    );
    if required {
        let mut bytes = Vec::new();
        archive.by_name(&path)?.read_to_end(&mut bytes)?;
        let adapter = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )?;
        ensure!(*adapter.this_class == class, "wrong section reader class");
        let common =
            "(Lnet/minecraft/world/level/chunk/LevelChunkSection;Ljava/lang/foreign/MemorySegment;";
        for (name, descriptor, enabled) in [
            (
                "clip",
                format!("{common}IIIIIIIII)V"),
                plan.includes("section.clip"),
            ),
            (
                "light",
                "(Lnet/minecraft/world/level/chunk/DataLayer;Ljava/lang/foreign/MemorySegment;J)I"
                    .to_owned(),
                plan.includes("section.light"),
            ),
            (
                "pack",
                format!("{common}IIIILjava/util/BitSet;L{class}$Observer;)I"),
                stream,
            ),
        ] {
            let mut methods = adapter.methods.iter().filter(|m| *m.name == *name);
            let method = methods.next();
            ensure!(
                method.is_some() == enabled && methods.next().is_none(),
                "unexpected or missing SectionRead.{name}"
            );
            if let Some(method) = method {
                ensure!(
                    method.descriptor.to_string() == descriptor
                        && method
                            .access_flags
                            .contains(Method::PUBLIC | Method::STATIC)
                        && !method.access_flags.contains(Method::NATIVE),
                    "incorrect SectionRead.{name} signature"
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabric_codegen::usage::{Mode, Selection};

    fn plan(keys: &[&str]) -> Result<Plan> {
        Selection::new(
            Mode::Selected,
            keys.iter().map(|s| (*s).to_owned()).collect(),
        )
        .plan()
    }

    #[test]
    #[ignore = "compiles all section variants with game types and exercises the production class files"]
    fn checked_sections() -> Result<()> {
        use crate::tools::{Tools, run};
        use std::env;
        let tools = Tools::new(false)?;
        let dir = tempfile::tempdir()?;
        let generated = dir.path();
        let mut compiler = tools.java("javac")?;
        compiler
            .args(["-proc:none", "-Xlint:all,-classfile", "-Werror", "-d"])
            .arg(generated)
            .arg("-cp")
            .arg(env::join_paths(tools.classpath()?)?);
        for (name, keys) in [
            ("clip", &["section.clip"][..]),
            ("stream", &["section.stream"]),
            ("light", &["section.light"]),
            ("cliplight", &["section.clip", "section.light"]),
            ("streamlight", &["section.stream", "section.light"]),
            ("probe", &["section.clip", "section.stream"]),
            (
                "combined",
                &["section.clip", "section.stream", "section.light"],
            ),
        ] {
            hooks::source(
                generated,
                &format!("{name}.SectionRead"),
                &template(&plan(keys)?),
                &mut compiler,
            )?;
        }
        for (name, body) in [
            (
                "SectionNeighborhood",
                include_str!("../../../../java/bridge/client/SectionNeighborhood.java.in"),
            ),
            (
                "SectionRevisions",
                include_str!("../../../../java/bridge/client/SectionRevisions.java.in"),
            ),
        ] {
            hooks::source(generated, &format!("cliplight.{name}"), body, &mut compiler)?;
        }
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/sections/java");
        // Compile the producer with real game descriptors. Replace only the
        // generated native sink, then run against the section probe doubles.
        let stream = selected(
            include_str!("../../../../java/bridge/client/SectionStream.java.in"),
            |key| matches!(key, "light" | "leaf_coverage"),
        );
        let leaves = include_str!("../../../../java/bridge/client/LeafCoverage.java.in");
        hooks::source(generated, "streamlight.LeafCoverage", leaves, &mut compiler)?;
        hooks::source(
            generated,
            "streamlight.SectionStream",
            &stream,
            &mut compiler,
        )?;
        compiler.arg(sources.join("streamlight/ClientApi.java"));
        run(compiler.arg(sources.join("probe/LightProbe.java")))?;
        // Link the real DataLayer before compiling the section stand-ins.
        let mut classpath = tools.classpath()?;
        classpath.insert(0, generated.to_owned());
        let classpath = env::join_paths(classpath)?;
        run(tools
            .java("java")?
            .args(["-Xcheck:jni", "-cp"])
            .arg(&classpath)
            .arg("probe.LightProbe"))?;

        // Compile stand-ins separately. If the descriptor of any simulated game
        // method differs, the previously compiled production code fails to link.
        run(tools
            .java("javac")?
            .args(["-proc:none", "-Xlint:all", "-Werror", "-d"])
            .arg(generated)
            .arg("-cp")
            .arg(generated)
            .arg("-sourcepath")
            .arg(&sources)
            .arg(sources.join("probe/SectionProbe.java"))
            .arg(sources.join("net/minecraft/world/level/block/Block.java")))?;
        run(tools
            .java("java")?
            .args(["-Xcheck:jni", "-cp"])
            .arg(generated)
            .arg("probe.SectionProbe"))?;

        // Recompile the same neighborhood source against deterministic game doubles.
        // Keep the original SectionRead bytecode. SectionPos normally boots the game
        // codecs via Vec3i. DataLayer shares a signed package with LevelChunkSection,
        // so both need doubles here. LightProbe above tests the real DataLayer.
        let mut probe = tools.java("javac")?;
        // Keep the real UV codec. Use synthetic face geometry and coverage
        // instead of booting a client and loading textures in a CPU test.
        let synthetic = leaves
            .lines()
            .filter(|line| !line.starts_with("import net.") || line.ends_with(".UVPair;"))
            .collect::<Vec<_>>()
            .join("\n");
        hooks::source(
            generated,
            "leaf.LeafCoverage",
            &format!("import static leaf.LeafProbe.*;\n{synthetic}"),
            &mut probe,
        )?;
        probe
            .args(["-proc:none", "-Xlint:all,-classfile", "-Werror", "-d"])
            .arg(generated)
            .arg("-cp")
            .arg(&classpath)
            .arg(generated.join("cliplight/SectionNeighborhood.java"));
        for file in [
            "net/minecraft/client/Minecraft.java",
            "net/minecraft/client/multiplayer/ClientLevel.java",
            "net/minecraft/client/multiplayer/ClientChunkCache.java",
            "net/minecraft/core/BlockPos.java",
            "net/minecraft/core/SectionPos.java",
            "net/minecraft/world/entity/Entity.java",
            "net/minecraft/core/registries/Registries.java",
            "net/minecraft/world/level/chunk/DataLayer.java",
            "net/minecraft/world/level/chunk/status/ChunkStatus.java",
            "probe/NeighborhoodProbe.java",
            "streamlight/StreamProbe.java",
            "leaf/LeafProbe.java",
        ] {
            probe.arg(sources.join(file));
        }
        run(&mut probe)?;
        run(tools
            .java("java")?
            .args(["-Xcheck:jni", "-cp"])
            .arg(&classpath)
            .arg("leaf.LeafProbe"))?;
        run(tools
            .java("java")?
            .args(["-Xcheck:jni", "--enable-native-access=ALL-UNNAMED", "-cp"])
            .arg(&classpath)
            .arg("probe.NeighborhoodProbe"))?;
        run(tools
            .java("java")?
            .args(["-Xcheck:jni", "-cp"])
            .arg(classpath)
            .arg("streamlight.StreamProbe"))
    }

    #[test]
    fn section_reader_keeps_only_the_selected_transfer_shapes() -> Result<()> {
        let server = template(&plan(&["server.snapshot_into"])?);
        assert!(server.contains("void clip("));
        assert!(!server.contains("Observer"));
        assert!(!server.contains("BitSet"));
        assert!(!server.contains("pack("));
        let rendering = template(&plan(&["section.stream"])?);
        assert!(rendering.contains("int pack("));
        assert!(rendering.contains("observer.first("));
        assert!(!rendering.contains("void clip("));
        for ordinary in [&server, &rendering] {
            assert!(!ordinary.contains("DataLayer"));
            assert!(!ordinary.contains("int light("));
        }
        let light = plan(&["section.light"])?;
        assert!(light.includes("section.read"));
        assert!(!light.includes("section.stream") && !light.includes("section.clip"));
        let source = template(&light);
        assert!(source.contains("int light("));
        assert!(!source.contains("private static void copy("));
        assert!(!source.contains("BlockState") && !source.contains("Observer"));
        let both = template(&plan(&["section.stream", "server.snapshot"])?);
        assert_eq!(both.matches("private static void copy(").count(), 1);
        assert!(both.contains("int pack(") && both.contains("void clip("));
        Ok(())
    }
}
