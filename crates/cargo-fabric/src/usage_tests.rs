//! Exercise the actual linked libraries and generated bridges, including a full-API
//! control for each of the five small fixture configurations.
use crate::{
    bridge,
    native::Project,
    tools::{self, Tools},
};
use anyhow::{Context, Result, ensure};
use fabric_codegen::usage::Mode;
use serde_json::{Value, json};
use std::{env, fs, path::Path, time::Instant};
use zip::ZipArchive;

fn compile_harness(tools: &Tools, project: &Project, jar: &Path, classes: &Path) -> Result<()> {
    let sources = project.root.join("tests/fixtures/usage/java");
    let mocks = project.root.join("tests/fixtures/interop/java");
    let mut cp = tools.classpath()?;
    cp.insert(0, jar.to_owned());
    tools::run(
        tools
            .java("javac")?
            .args([
                "-proc:none",
                "-encoding",
                "UTF-8",
                "-Xlint:all,-classfile",
                "-Werror",
                "-classpath",
            ])
            .arg(env::join_paths(cp)?)
            .arg("-sourcepath")
            .arg(env::join_paths([&sources, &mocks])?)
            .arg("-d")
            .arg(classes)
            .arg(sources.join("dev/rustfabric/usage/Measure.java"))
            .arg(sources.join("dev/rustfabric/usage/InventoryChecks.java"))
            .arg(sources.join("dev/rustfabric/usage/CacheChecks.java"))
            .arg(sources.join("net/minecraft/core/registries/BuiltInRegistries.java"))
            .arg(mocks.join("net/fabricmc/fabric/api/event/Event.java"))
            // Full bridges register server decoration hooks against the same test event type.
            .arg(project.root.join("tests/fixtures/samples/java/net/fabricmc/fabric/api/event/lifecycle/v1/ServerLifecycleEvents.java"))
            .arg(
                mocks.join(
                    "net/fabricmc/fabric/api/client/event/lifecycle/v1/ClientTickEvents.java",
                ),
            )
            .arg(mocks.join("net/minecraft/client/Minecraft.java"))
            .arg(sources.join("net/minecraft/client/player/LocalPlayer.java"))
            .arg(sources.join("net/minecraft/world/item/ItemStack.java")),
    )
}

// A dispatch-only reference to a lifecycle key can retain its marker at
// opt-level 0 even when release discovery eliminates it. Exercise both the
// marker-bearing linked probe and the actual packaged class selection.
#[test]
#[ignore = "checks event discovery and packaging with unoptimized native libraries"]
fn checked_debug_event_selection() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("usage-fixture"), None)?;
    for (case, features, expected) in [
        ("empty", vec![], vec![]),
        ("async", vec!["fabric/async"], vec![]),
        (
            "tick",
            vec!["tick"],
            vec!["event.ClientTickEvents.END_CLIENT_TICK"],
        ),
        (
            "lifecycle",
            vec!["lifecycle"],
            vec![
                "event.ClientLifecycleEvents.CLIENT_STOPPING",
                "event.ClientPlayConnectionEvents.DISCONNECT",
                "event.ClientPlayConnectionEvents.JOIN",
            ],
        ),
    ] {
        project.features = features.into_iter().map(String::from).collect();
        let lib = project.build(&tools, &tools::platform(), false, true)?;
        let plan = lib.metadata.selection()?.plan()?;
        assert_eq!(plan.selection.mode, Mode::Selected);
        assert_eq!(
            plan.selection.calls,
            expected.iter().copied().map(String::from).collect(),
            "{case}"
        );
        assert_eq!(plan.events.len(), expected.len(), "{case}");
        let jar = bridge::package(&tools, &project, &[lib], &format!("-dev-{case}"))?;
        let source = fs::read_to_string(jar.with_extension("java"))?;
        let archive = ZipArchive::new(fs::File::open(jar)?)?;
        let adapter = "dev/rustfabric/usage/NativeBridge$ClientAdapters.class";
        assert_eq!(
            archive.index_for_name(adapter).is_some(),
            !expected.is_empty(),
            "{case}"
        );
        assert_eq!(
            source.matches(".register(").count(),
            expected.len(),
            "{case}"
        );
        assert_eq!(
            source.contains("int dispatch("),
            !expected.is_empty(),
            "{case}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "checks isolated PLAY registration and generated Java with the managed JDK"]
fn checked_usage_play_channel() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("usage-fixture"), None)?;
    for play in [false, true] {
        project.features = if play { vec!["play".into()] } else { vec![] };
        let lib = project.build(&tools, &tools::platform(), false, true)?;
        let plan = lib.metadata.selection()?.plan()?;
        assert!(plan.events.is_empty());
        assert_eq!(plan.includes("server.play"), play);
        assert_eq!(plan.includes("server.context"), play);
        assert!(!plan.includes("server.commands"));
        let suffix = if play { "-play" } else { "-no-play" };
        let jar = bridge::package(&tools, &project, &[lib], suffix)?;
        if play {
            let classes = tempfile::tempdir()?;
            let sources = project.root.join("tests/fixtures/usage/play");
            let sessions = classes.path().join("PlaySessionChecks.java");
            fs::write(
                &sessions,
                fs::read_to_string(sources.join("PlaySessionChecks.java.in"))?.replace(
                    "@PLAY_SESSIONS@",
                    include_str!("../../../java/bridge/ServerPlaySessions.java.in"),
                ),
            )?;
            tools::run(
                tools
                    .java("javac")?
                    .args([
                        "-proc:none",
                        "-encoding",
                        "UTF-8",
                        "-Xlint:all",
                        "-Werror",
                        "-classpath",
                    ])
                    .arg(&jar)
                    .arg("-d")
                    .arg(classes.path())
                    .arg(sources.join("FabricLoader.java"))
                    .arg(sources.join("PlayChecks.java"))
                    .arg(&sessions),
            )?;
            tools::run(
                tools
                    .java("java")?
                    .args(["-ea", "-cp"])
                    .arg(classes.path())
                    .arg("dev.rustfabric.usage.PlaySessionChecks"),
            )?;
            for scenario in ["complete", "rejected"] {
                tools::run(
                    tools
                        .java("java")?
                        .args(["--enable-native-access=ALL-UNNAMED", "-ea", "-Xcheck:jni"])
                        .arg(format!("-Drustfabric.cache={}", classes.path().display()))
                        .arg("-cp")
                        .arg(env::join_paths([classes.path(), &jar])?)
                        .arg("dev.rustfabric.usage.PlayChecks")
                        .arg(scenario),
                )?;
            }
        }
        let source = fs::read_to_string(jar.with_extension("java"))?;
        assert_eq!(source.contains("playDispatch("), play);
        assert!(!source.contains("playDispatchWithEvents("));
        let archive = ZipArchive::new(fs::File::open(jar)?)?;
        for name in [
            "ServerCommands",
            "ServerCommands$PlayData",
            "ServerCommands$PlayRoute",
            "ServerCommands$PlaySession",
        ] {
            assert_eq!(
                archive
                    .index_for_name(&format!("dev/rustfabric/usage/{name}.class"))
                    .is_some(),
                play
            );
        }
        for entry in archive.file_names() {
            assert!(!entry?.starts_with("io/netty/"));
        }
    }
    Ok(())
}

// One plugin wires the selected per-reload events. Installing that service
// does not add a dispatch into Rust. Count each context listener separately.
fn model_services(java: &str, plan: &fabric_codegen::usage::Plan) -> Result<usize> {
    const PLUGIN: &str = "net.fabricmc.fabric.api.client.model.loading.v1.ModelLoadingPlugin";
    let mut factories = std::collections::BTreeSet::new();
    for event in &plan.events {
        if let Some(factory) = &event.model_factory {
            ensure!(
                event.owner == format!("{PLUGIN}$Context") && factories.insert(factory),
                "unexpected model event {}.{}",
                event.owner,
                factory
            );
        }
    }
    let services = usize::from(!factories.is_empty());
    ensure!(
        java.matches(&format!("{PLUGIN}.register(plugin ->"))
            .count()
            == services,
        "expected {services} shared model plugin registrations"
    );
    for name in factories {
        ensure!(
            java.matches(&format!("plugin.{name}().register(")).count() == 1,
            "expected one listener for {PLUGIN}.Context.{name}"
        );
    }
    Ok(services)
}

#[test]
fn shared_plugin_does_not_hide_duplicate_model_callbacks() -> Result<()> {
    use fabric_codegen::usage::Selection;
    let keys = fabric_codegen::events()
        .into_iter()
        .filter(|event| event.model_factory.is_some())
        .take(2)
        .map(|event| event.key())
        .collect();
    let plan = Selection::new(Mode::Selected, keys).plan()?;
    let mut helpers = Vec::new();
    fabric_codegen::model_adapters(&plan, &mut helpers);
    let java = helpers.join("\n");
    assert_eq!(model_services(&java, &plan)?, 1);
    let [first, second] = plan.events.as_slice() else {
        anyhow::bail!("two model events required")
    };
    let name = |event: &fabric_codegen::Event| {
        format!("plugin.{}()", event.model_factory.as_ref().unwrap())
    };
    let duplicate = java.replace(&name(second), &name(first));
    assert_eq!(
        duplicate.matches(".register(").count(),
        java.matches(".register(").count()
    );
    assert!(model_services(&duplicate, &plan).is_err());
    assert!(
        model_services(
            &java.replace("ModelLoadingPlugin.register", "Other.register"),
            &plan
        )
        .is_err()
    );
    Ok(())
}

#[test]
#[ignore = "builds fixture variants and runs them under a managed JVM"]
fn checked_usage() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("usage-fixture"), None)?;
    fs::create_dir_all(&project.target)?;
    let classes = tempfile::tempdir_in(&project.target)?;
    let mut results = Vec::new();
    let mut sizes = std::collections::BTreeMap::new();
    for full in [false, true] {
        for case in [
            "display",
            "identity",
            "details",
            "whole",
            "empty",
            "tick",
            "items",
            "blocks",
            "combined",
            "indirect",
            "reflection",
        ] {
            let inventory = matches!(case, "display" | "whole");
            let stack = matches!(case, "identity" | "details" | "whole");
            let snapshot = inventory || stack;
            if full && (snapshot || matches!(case, "indirect" | "reflection")) {
                continue;
            }
            let tick = !matches!(case, "empty" | "reflection");
            let ids = matches!(case, "identity" | "whole");
            let items = ids || matches!(case, "items" | "combined");
            let blocks = matches!(case, "blocks" | "combined");
            let reads = if case == "indirect" { 3 } else { 0 };
            let all = full || case == "reflection";
            project.features = if case == "empty" {
                vec![]
            } else {
                vec![case.into()]
            };
            project.full_api = full;
            let start = Instant::now();
            let lib = project.build(&tools, &tools::platform(), true, false)?;
            let build = start.elapsed();
            let plan = lib.metadata.selection()?.plan()?;
            assert_eq!(
                plan.selection.mode,
                if all { Mode::Full } else { Mode::Selected }
            );
            if !all {
                let mut expected = std::collections::BTreeSet::new();
                if tick {
                    expected.insert("event.ClientTickEvents.END_CLIENT_TICK");
                }
                if items && !ids {
                    expected.insert("table.items");
                }
                if blocks {
                    expected.insert("table.blocks");
                }
                if reads > 0 {
                    expected.insert("method.Minecraft.has_singleplayer_server");
                }
                if snapshot {
                    expected.extend(["method.Minecraft.player", "method.LocalPlayer.inventory"]);
                }
                if inventory {
                    expected.extend(["snapshot.Inventory", "field.count", "field.name"]);
                }
                if stack {
                    expected.extend(["method.Inventory.stack", "snapshot.ItemStack"]);
                }
                if ids {
                    expected.insert("field.item");
                }
                if matches!(case, "details" | "whole") {
                    expected.extend(["field.damage", "field.max_damage", "field.is_stackable"]);
                }
                assert_eq!(
                    plan.selection.calls,
                    expected.into_iter().map(str::to_owned).collect(),
                    "{case}"
                );
            }
            let mode = if full { "full" } else { "selected" };
            let jar = bridge::package(&tools, &project, &[lib], &format!("-{case}-{mode}"))?;
            let package = start.elapsed();
            let report: Value =
                serde_json::from_slice(&fs::read(jar.with_extension("bindings.json"))?)?;
            let path = |key: &str| {
                project
                    .target
                    .join(report["sources"][key].as_str().unwrap())
            };
            let java = fs::read_to_string(path("bridge"))?;
            let rust = fs::read_to_string(path("bindings"))?;
            let mut archive = ZipArchive::new(fs::File::open(&jar)?)?;
            // A reflection escape or explicit full API must not create
            // services with side effects, even with all methods present.
            assert!(!plan.includes("content.builtin_packs"));
            assert!(
                archive
                    .index_for_name(crate::native::assets::PACK_INDEX)
                    .is_none()
            );

            for name in [
                "ContentPacks",
                "ClientHooks",
                "SectionStream",
                "VulkanBridge",
                "Startup",
                "OptionsPage",
            ] {
                let path = format!("dev/rustfabric/usage/{name}.class");
                assert!(
                    archive.index_for_name(&path).is_none(),
                    "{case} retained {path}"
                );
            }
            let mut has = |name: &str| {
                archive
                    .by_name(&format!("dev/rustfabric/usage/NativeBridge${name}.class"))
                    .is_ok()
            };
            assert_eq!(has("ServerAdapters"), all);
            assert_eq!(has("ClientAdapters"), all || tick);
            assert_eq!(has("ItemTable"), all || items);
            assert_eq!(has("Snapshots"), all || snapshot);
            assert_eq!(java.contains("int dispatch("), all || tick);
            assert_eq!(java.contains("byte[] itemKeys("), all || items);
            assert_eq!(java.contains("byte[] blockKeys("), all || blocks);
            assert_eq!(java.contains("byte[] stackData("), all || snapshot);
            assert_eq!(
                java.contains("ThreadLocal<byte[]> SCRATCH"),
                all || snapshot
            );
            assert_eq!(java.contains("void writeName("), all || inventory);
            assert_eq!(java.contains("ITEMS.put("), all || ids);
            assert_eq!(java.contains("stack.getItem()"), all || ids);
            assert_eq!(java.contains("stack.getHoverName()"), all || inventory);
            assert_eq!(java.contains("stack.getCount()"), all || inventory);
            assert_eq!(
                java.contains("stack.getDamageValue()"),
                all || matches!(case, "details" | "whole")
            );
            assert_eq!(rust.contains("net.minecraft.client.Minecraft"), all || tick);
            assert_eq!(rust.contains("net.minecraft.server.MinecraftServer"), all);
            assert_eq!(rust.contains("hasSingleplayerServer"), all || reads > 0);
            let mut adapters = java.matches(".register(").count();
            if plan.command_registration().is_some() {
                // The command observer and built-in catalog share the one
                // listener installed by ServerCommands, outside NativeBridge.
                let commands = fs::read_to_string(path("commands"))?;
                assert_eq!(
                    commands
                        .matches("CommandRegistrationCallback.EVENT.register(")
                        .count(),
                    1
                );
                assert!(java.contains("ServerCommands.observeRegistration()"));
                adapters += 1;
            }
            let services = model_services(&java, &plan)?;
            assert_eq!(adapters, plan.events.len() + services);
            if results.is_empty() {
                compile_harness(&tools, &project, &jar, classes.path())?;
            }
            let mut cp = tools.classpath()?;
            cp.insert(0, jar.clone());
            cp.insert(0, classes.path().to_owned());
            let checks: &[&str] = match case {
                "identity" => &["dev.rustfabric.usage.Measure", "early"],
                "display" => &["dev.rustfabric.usage.InventoryChecks"],
                _ => &[],
            };
            if !checks.is_empty() {
                // Keep first-use order and snapshot stress independent of
                // the startup and tick probes below.
                tools::run(
                    tools
                        .java("java")?
                        .args(["--enable-native-access=ALL-UNNAMED", "-Xcheck:jni"])
                        .arg(format!("-Drustfabric.cache={}", classes.path().display()))
                        .arg("-cp")
                        .arg(env::join_paths(&cp)?)
                        .args(checks),
                )?;
            }
            if !full && case == "empty" {
                tools::run(
                    tools
                        .java("java")?
                        .args(["-Xcheck:jni", "-cp"])
                        .arg(classes.path())
                        .arg("dev.rustfabric.usage.CacheChecks")
                        .arg(&jar)
                        .arg(classes.path().join("cache-checks")),
                )?;
            }
            let mut startup = vec![];
            let mut memory = vec![];
            let mut stack_reads = [0_u64; 7];
            for _ in 0..3 {
                let output = tools
                    .java("java")?
                    .args([
                        "--enable-native-access=ALL-UNNAMED",
                        "-Xcheck:jni",
                        "-Xms32m",
                        "-Xmx128m",
                    ])
                    .arg(format!("-Drustfabric.cache={}", classes.path().display()))
                    .arg("-cp")
                    .arg(env::join_paths(&cp)?)
                    .arg("dev.rustfabric.usage.Measure")
                    .args([
                        tick.to_string(),
                        u8::from(items).to_string(),
                        u8::from(blocks).to_string(),
                        reads.to_string(),
                        case.to_owned(),
                    ])
                    .output()?;
                let stdout = String::from_utf8(output.stdout)?;
                let stderr = String::from_utf8(output.stderr)?;
                ensure!(
                    output.status.success()
                        && ![&stdout, &stderr]
                            .iter()
                            .any(|s| s.contains("WARNING in native method")
                                || s.contains("WARNING: JNI")),
                    "{case} failed under the JVM\n{stdout}\n{stderr}"
                );
                let ticks = stdout
                    .lines()
                    .filter(|s| s.starts_with("usage:"))
                    .collect::<Vec<_>>();
                if tick {
                    assert_eq!(ticks, ["usage:tick 1", "usage:tick 2", "usage:tick 3"]);
                } else {
                    assert!(ticks.is_empty());
                }
                let values = stdout
                    .lines()
                    .find_map(|s| s.strip_prefix("measure "))
                    .context("missing measurement")?
                    .split_whitespace()
                    .map(str::parse::<u64>)
                    .collect::<Result<Vec<_>, _>>()?;
                ensure!(values.len() == 12, "invalid measurements for {case}");
                startup.push(values[0]);
                memory.push(values[1]);
                assert_eq!(values[2..5], [u64::from(items), u64::from(blocks), reads]);
                stack_reads.copy_from_slice(&values[5..]);
            }
            startup.sort_unstable();
            memory.sort_unstable();
            let bytes = jar.metadata()?.len();
            if full {
                ensure!(
                    bytes > sizes[case],
                    "{case}: selection should reduce the JAR size"
                );
            } else {
                sizes.insert(case, bytes);
            }
            let row = json!({
                "fixture": case,
                "mode": plan.selection.mode,
                "native_build_ms": build.as_millis(),
                "package_ms": package.as_millis(),
                "startup_ns": startup[1],
                "jvm_used_bytes": memory[1],
                "jar_bytes": bytes,
                "item_initializations": u8::from(items),
                "block_initializations": u8::from(blocks),
                "tick_callbacks": if tick { 3 } else { 0 },
                "jni_getters": reads + 6 * u64::from(snapshot) + 3 * u64::from(stack),
                "snapshot_transfers": 3 * (u8::from(inventory) + u8::from(stack)),
                "registry_transfers": u8::from(items) + u8::from(blocks),
                "java_stack_reads": {
                    "is_empty": stack_reads[0],
                    "item": stack_reads[1],
                    "count": stack_reads[2],
                    "damage": stack_reads[3],
                    "max_damage": stack_reads[4],
                    "is_stackable": stack_reads[5],
                    "name": stack_reads[6],
                },
                "generated_binding_bytes": rust.len(),
                "java_source_bytes": java.len()
            });
            println!("{row}");
            results.push(row);
        }
    }
    fs::write(
        project.target.join("usage-matrix.json"),
        serde_json::to_vec_pretty(&results)?,
    )?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "cross-builds two different target selections"]
fn checked_target_usage() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("usage-fixture"), None)?;
    project.features = vec!["target-specific".into()];
    let libs = ["linux-x86_64", "windows-x86_64"]
        .map(|target| project.build(&tools, target, true, false))
        .into_iter()
        .collect::<Result<Vec<_>>>()?;
    assert_eq!(libs[0].metadata.selection()?.plan()?.events.len(), 0);
    assert_eq!(libs[1].metadata.selection()?.plan()?.events.len(), 1);
    assert!(
        bridge::package(&tools, &project, &libs, "-mismatch")
            .unwrap_err()
            .to_string()
            .contains("binding usage")
    );
    Ok(())
}

/// A marker before a callback must preserve calls inside that callback during
/// probe compilation, even when the optimizer can see all registry setup.
#[test]
#[ignore = "packages player context fixtures in both native profiles"]
fn checked_actor_discovery() -> Result<()> {
    let tools = Tools::new(false)?;
    for (fixture, commands) in [("lifecycle-fixture", false), ("commands-fixture", true)] {
        let mut project = Project::find(Some(fixture), None)?;
        if commands {
            project.features.push("transfers".into());
        }
        for (release, suffix) in [(false, "-actor-debug"), (true, "-actor-release")] {
            let lib = project.build(&tools, &tools::platform(), release, false)?;
            let plan = lib.metadata.selection()?.plan()?;
            assert_eq!(plan.selection.mode, Mode::Selected, "{fixture}{suffix}");
            assert!(plan.includes("server.context"));
            assert!(plan.includes("server.player_context"));
            assert!(plan.includes("server.player_name"));
            for call in [
                "server.held_name",
                "server.commands",
                "server.permissions",
                "server.level_java",
                "server.source_java",
                "server.command_java",
            ] {
                assert_eq!(
                    plan.includes(call),
                    commands,
                    "{call} for {fixture}{suffix}"
                );
            }

            let jar = bridge::package(&tools, &project, &[lib], suffix)?;
            let report: Value =
                serde_json::from_slice(&fs::read(jar.with_extension("bindings.json"))?)?;
            let read = |key: &str| {
                fs::read_to_string(
                    project
                        .target
                        .join(report["sources"][key].as_str().unwrap()),
                )
            };
            let bridge = read("bridge")?;
            let context = read("commands")?;
            assert!(bridge.contains("playerCommandSource("));
            assert!(context.contains("playerName("));
            assert_eq!(bridge.contains("ServerCommands.install("), commands);
            assert_eq!(bridge.contains("commandDispatch("), commands);
            assert_eq!(bridge.contains("commandDispatchWithEvents("), commands);
            assert_eq!(context.contains("commandDispatch("), commands);
            assert_eq!(context.contains("heldName("), commands);
            assert_eq!(context.contains("commandLevel("), commands);
            assert_eq!(context.contains("commandSource("), commands);
            assert_eq!(context.contains("commandInput("), commands);
            assert_eq!(
                context
                    .matches("CommandRegistrationCallback.EVENT.register(")
                    .count(),
                usize::from(commands)
            );
            assert_eq!(
                bridge.contains("ServerCommands.observeRegistration()"),
                commands
            );
            assert!(!bridge.contains("v2.CommandRegistrationCallback.EVENT.register("));
            assert_eq!(
                bridge.contains("ClientCommandRegistrationCallback.EVENT.register("),
                !commands
            );
        }
    }
    Ok(())
}
