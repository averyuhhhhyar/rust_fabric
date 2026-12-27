//! Exercise the production adapter with deterministic Java event sources.
//! Only the copy compiled for this check gets a transition counter.
use super::{Project, Result, Tools, bridge, ensure, env, include_sources, tools};

#[test]
#[ignore = "builds a release mod and runs twenty independent checked JVMs"]
fn checked_event_filters() -> Result<()> {
    let tools = Tools::new(false)?;
    let project = Project::find(Some("ticks-fixture"), None)?;
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let plan = lib.metadata.selection()?.plan()?;
    ensure!(!plan.full(), "selected mode silently fell back to full API");
    ensure!(plan.events.len() == 4 && plan.filters.len() == 4);
    ensure!(plan.filters[&62].len() == 2 && plan.filters[&63].len() == 2);
    ensure!(plan.filters[&37].len() == 1 && plan.filters[&37][0].key == "filter.37.ready");
    ensure!(!plan.includes("table.items") && !plan.includes("table.blocks"));
    let jar = bridge::package(&tools, &project, &[lib], "-checked")?;
    bridge::verify(&tools, &project, &jar)?;
    execute(
        &tools,
        &project,
        jar,
        "ticks",
        "dev.rustfabric.ticks.Check",
        &[
            "entry",
            "history",
            "changes",
            "dynamic",
            "nested",
            "predicate",
            "repeated",
            "once",
            "cooldown",
            "phase",
            "exit",
            "sparse",
            "snapshot",
            "parallel",
            "guards",
            "shared",
            "servers",
            "server_guard",
            "ready",
            "ready_routes",
        ],
        Adapter::Instrumented,
    )
}

#[test]
#[ignore = "checks production interaction filters on a dedicated checked JVM"]
fn checked_interaction_filters() -> Result<()> {
    let tools = Tools::new(false)?;
    let project = Project::find(Some("interactions-fixture"), None)?;
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let plan = lib.metadata.selection()?.plan()?;
    ensure!(!plan.full() && plan.filtered_interactions() && !plan.filtered_ticks());
    ensure!(plan.events.len() == 3 && plan.filters.len() == 3);
    // Different call orders and 130 identical listeners retain one group each.
    ensure!(plan.filters[&109].len() == 3);
    ensure!(!plan.includes("table.items") && !plan.includes("table.blocks"));
    let jar = bridge::package(&tools, &project, &[lib], "-checked")?;
    execute(
        &tools,
        &project,
        jar,
        "interactions",
        "dev.rustfabric.actions.Check",
        &["hands"],
        Adapter::Instrumented,
    )
}

#[test]
#[ignore = "checks five selected and one full release payload with the managed JDK"]
fn checked_snapshot_filters() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("samples-fixture"), None)?;
    for mode in ["count", "identity", "motion", "mixed", "pending"] {
        project.features = if mode == "count" {
            Vec::new()
        } else {
            vec![mode.to_owned()]
        };
        let lib = project.build(&tools, &tools::platform(), true, false)?;
        let plan = lib.metadata.selection()?.plan()?;
        ensure!(!plan.full() && plan.filters.len() == 1 && plan.filters.contains_key(&38));
        ensure!(plan.events.len() == if mode == "pending" { 2 } else { 1 });
        ensure!(plan.publication_words() == if mode == "pending" { 544 } else { 512 });
        ensure!(plan.has_type("LocalPlayer") == (mode == "mixed"));
        ensure!(plan.has_type("ClientLevel") == (mode == "mixed"));
        ensure!(plan.includes("snapshot.Inventory") == (mode != "motion"));
        ensure!(plan.includes("field.name") == (mode == "mixed"));
        ensure!(plan.includes("table.items") == (mode == "identity"));
        ensure!(!plan.includes("table.blocks") && !plan.includes("snapshot.ItemStack"));
        let shape = match mode {
            "mixed" => (6, 4),
            "motion" => (2, 4),
            _ => (3, 1),
        };
        ensure!((plan.layout.objects, plan.layout.scalars) == shape);
        let jar = bridge::package(&tools, &project, &[lib], &format!("-{mode}"))?;
        let cases: &[&str] = if mode == "mixed" {
            &["mixed", "vitals", "vectors"]
        } else {
            &[mode]
        };
        execute(
            &tools,
            &project,
            jar,
            "samples",
            "dev.rustfabric.samples.Check",
            cases,
            Adapter::Instrumented,
        )?;
    }
    project.full_api = true;
    project.features = vec!["mixed".into()];
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let plan = lib.metadata.selection()?.plan()?;
    ensure!(plan.full() && plan.filters.contains_key(&38));
    ensure!((plan.layout.objects, plan.layout.scalars) == (6, 4));
    let jar = bridge::package(&tools, &project, &[lib], "-mixed-full")?;
    let source = std::fs::read_to_string(jar.with_extension("java"))?;
    ensure!(source.matches("Tick38::accept").count() == 1);
    ensure!(source.matches("stackData(player.getInventory())").count() == 1);
    ensure!(source.contains("frame.values = new long[4]"));
    execute(
        &tools,
        &project,
        jar,
        "samples",
        "dev.rustfabric.samples.Check",
        &["full"],
        Adapter::Packaged,
    )
}

#[test]
#[ignore = "stresses the real Rust publication path in two checked JVMs"]
fn checked_tick_publication() -> Result<()> {
    let tools = Tools::new(false)?;
    let project = Project::find(Some("ticks-fixture"), None)?;
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let jar = bridge::package(&tools, &project, &[lib], "-publication")?;
    execute(
        &tools,
        &project,
        jar,
        "ticks",
        "dev.rustfabric.ticks.Publication",
        &["dynamic", "ready"],
        Adapter::Packaged,
    )
}

#[test]
#[ignore = "runs the real busy-word publication protocol in checked JVMs"]
fn checked_async_admission() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("samples-fixture"), None)?;
    project.features = vec!["gated".into()];
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let plan = lib.metadata.selection()?.plan()?;
    ensure!(plan.publication_words() == 544 && !plan.scoped_ticks());
    let jar = bridge::package(&tools, &project, &[lib], "-gated")?;
    execute(
        &tools,
        &project,
        jar,
        "samples",
        "dev.rustfabric.samples.Check",
        &["gated"],
        Adapter::Instrumented,
    )?;
    project.features = vec!["admission".into()];
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let plan = lib.metadata.selection()?.plan()?;
    ensure!(!plan.full() && plan.events.len() == 4);
    ensure!(plan.publication_words() == 576 && plan.scoped_ticks());
    ensure!(plan.session_join.is_some() && !plan.has_type("PacketSender"));
    ensure!(plan.admission().collect::<Vec<_>>() == [(37, 512), (38, 544)]);
    ensure!(plan.includes("field.count") && !plan.includes("field.name"));
    let jar = bridge::package(&tools, &project, &[lib], "-admission")?;
    bridge::check_session_archive(&project, &jar)?;
    execute(
        &tools,
        &project,
        jar,
        "samples",
        "dev.rustfabric.samples.Check",
        &[
            "admission",
            "wide",
            "backlog",
            "scopes",
            "network",
            "replacement",
            "peer_history",
        ],
        Adapter::Instrumented,
    )
}

enum Adapter {
    Instrumented,
    Packaged,
}

#[test]
#[ignore = "checks published item filters with a managed checked JVM"]
fn checked_held_interactions() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("interactions-fixture"), None)?;
    project.features = vec!["held".into()];
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let plan = lib.metadata.selection()?.plan()?;
    ensure!(!plan.full() && plan.held_interactions() && !plan.filtered_ticks());
    ensure!(plan.events.len() == 2 && plan.filters[&109].len() == 2);
    ensure!(plan.held_cleanup.len() == 3 && plan.adapter_events().count() == 5);
    ensure!(
        plan.filters[&109]
            .iter()
            .map(|f| f.interaction.and_then(|a| a.held))
            .eq([Some(1), Some(2)])
    );
    ensure!(!plan.includes("table.items") && !plan.includes("table.blocks"));
    let jar = bridge::package(&tools, &project, &[lib], "-held")?;
    execute(
        &tools,
        &project,
        jar,
        "interactions",
        "dev.rustfabric.actions.HeldCheck",
        &["held", "held-one", "held-many", "held-late"],
        Adapter::Instrumented,
    )
}

// Instrument the statement inside its original exception handler. The result
// declaration can move independently of the transition into native code.
fn count_transitions(source: &str) -> Result<String> {
    let mut calls = source.lines().filter(|line| line.contains("= dispatch("));
    let Some(call) = calls.next() else {
        anyhow::bail!("missing dispatch assignment in NativeBridge");
    };
    ensure!(
        calls.next().is_none() && call.matches("= dispatch(").count() == 1,
        "ambiguous dispatch assignment in NativeBridge"
    );
    let indent = &call[..call.len() - call.trim_start().len()];
    Ok(source.replacen(
        call,
        &format!("{indent}Check.transitions.incrementAndGet();\n{call}"),
        1,
    ))
}

#[test]
fn transition_counter_tracks_the_production_dispatch_site() -> Result<()> {
    let template = include_str!("../../../../java/bridge/Events.java.in");
    let counter = "Check.transitions.incrementAndGet();";
    let instrumented = count_transitions(template)?;
    ensure!(instrumented.matches(counter).count() == 1);
    ensure!(
        instrumented
            .split_once(counter)
            .is_some_and(|(_, after)| after.trim_start().starts_with("result = dispatch("))
    );
    ensure!(
        count_transitions("int result = dispatch(1);")?
            == format!("{counter}\nint result = dispatch(1);")
    );
    ensure!(count_transitions("private static native int dispatch();").is_err());
    ensure!(count_transitions(&template.repeat(2)).is_err());
    Ok(())
}

fn execute(
    tools: &Tools,
    project: &Project,
    jar: std::path::PathBuf,
    fixture: &str,
    main: &str,
    modes: &[&str],
    adapter: Adapter,
) -> Result<()> {
    let work = tempfile::tempdir_in(&project.target)?;
    let source_text = std::fs::read_to_string(jar.with_extension("java"))?;
    let source = project
        .root
        .join("tests/fixtures")
        .join(fixture)
        .join("java");
    let shared = project
        .root
        .join("tests/fixtures/interop/java/net/fabricmc/fabric/api");
    let mut classpath = tools.classpath()?;
    classpath.insert(0, jar);
    let mut javac = tools.java("javac")?;
    javac
        .args(["-proc:none", "-Xlint:all,-classfile", "-Werror", "-d"])
        .arg(work.path())
        .arg("-classpath")
        .arg(env::join_paths(&classpath)?)
        .arg("-sourcepath")
        .arg(&source)
        .arg(shared.join("event/Event.java"));
    if modes != ["full"] {
        ensure!(
            source_text.contains("START_CLIENT_TICK")
                == (fixture == "ticks" || modes.contains(&"admission")),
            "unused tick survived selection"
        );
    }
    ensure!(
        source_text.contains("class ItemTable")
            == (modes == ["full"] || (fixture == "samples" && modes == ["identity"])),
        "unexpected or missing item table"
    );
    match adapter {
        Adapter::Instrumented => {
            let instrumented = count_transitions(&source_text)?;
            let instrumented = if modes.contains(&"held") {
                let scan = "for (Rule rule : rules)";
                let scratch = "ThreadLocal.withInitial(Mask::new)";
                ensure!(source_text.matches(scan).count() == 1);
                ensure!(source_text.matches(scratch).count() == 1);
                instrumented
                    .replace(scan, &format!("HeldCheck.scans++; {scan}"))
                    .replace(scratch, &format!("HeldCheck.scratch({scratch})"))
            } else {
                instrumented
            };
            let bridge = work.path().join("NativeBridge.java");
            std::fs::write(&bridge, instrumented)?;
            javac.arg(bridge);
        }
        Adapter::Packaged if fixture == "ticks" => {
            // No class shadows NativeBridge in the publication stress test.
            javac.arg(
                project
                    .root
                    .join("tests/fixtures/ticks/publication/Publication.java"),
            );
        }
        Adapter::Packaged => {}
    }
    if fixture == "samples" {
        let usage = project.root.join("tests/fixtures/usage/java/net/minecraft");
        for name in [
            "core/DefaultedRegistry.java",
            "core/registries/BuiltInRegistries.java",
            "resources/Identifier.java",
            "network/chat/Component.java",
            "world/item/Item.java",
            "world/level/block/Block.java",
        ] {
            javac.arg(usage.join(name));
        }
    }
    if matches!(fixture, "ticks" | "samples") {
        javac.arg(shared.join("client/event/lifecycle/v1/ClientTickEvents.java"));
    } else {
        ensure!(
            !source_text.contains("TickContexts"),
            "unexpected tick contexts"
        );
    }
    if modes.contains(&"held") {
        include_sources(
            &project.root.join("tests/fixtures/interactions/held"),
            &mut javac,
        )?;
    }
    include_sources(&source, &mut javac)?;
    tools::run(&mut javac)?;
    classpath.insert(0, work.path().to_owned());
    let classpath = env::join_paths(classpath)?;
    for mode in modes {
        let result = tools
            .java("java")?
            .args([
                "--enable-native-access=ALL-UNNAMED",
                "-Xcheck:jni",
                "-XX:MaxJNILocalCapacity=512",
            ])
            .arg(format!("-Drustfabric.cache={}", work.path().display()))
            .arg("-cp")
            .arg(&classpath)
            .arg(main)
            .arg(mode)
            .env("RUST_FABRIC_TICKS", mode)
            .output()?;
        let out = String::from_utf8_lossy(&result.stdout);
        let err = String::from_utf8_lossy(&result.stderr);
        ensure!(
            result.status.success()
                && out.contains("passed with")
                && !out.contains("WARNING")
                && !err.contains("WARNING")
                && !err.contains("Exception in thread"),
            "checked {fixture} filters {mode} failed: {out} {err}"
        );
        print!("{out}");
    }
    Ok(())
}

#[test]
#[ignore = "checks full-API discovery of both held item publications and filters"]
fn checked_held_full_registration() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("interactions-fixture"), None)?;
    project.features = vec!["held-game".into()];
    project.full_api = true;
    let lib = project.build(&tools, &tools::platform(), true, false)?;
    let plan = lib.metadata.selection()?.plan()?;
    ensure!(plan.full() && plan.held_interactions() && plan.includes("server.held_filters"));
    ensure!(plan.held_cleanup.is_empty() && plan.filters[&109].len() == 2);
    let jar = bridge::package(&tools, &project, &[lib], "-held-full")?;
    let source = std::fs::read_to_string(jar.with_extension("java"))?;
    ensure!(
        source
            .matches("ServerPlayConnectionEvents.DISCONNECT.register(")
            .count()
            == 1
    );
    ensure!(source.matches("Held.observers |=").count() == 4);
    ensure!(source.matches("selected.choose(a0, a1, a2)").count() == 1);
    Ok(())
}

#[test]
#[ignore = "checks full-API fallback and the generated Java with a debug cdylib"]
fn checked_full_event_filters() -> Result<()> {
    let tools = Tools::new(false)?;
    let mut project = Project::find(Some("ticks-fixture"), None)?;
    project.full_api = true;
    let lib = project.build(&tools, &tools::platform(), false, false)?;
    let plan = lib.metadata.selection()?.plan()?;
    ensure!(plan.full(), "full API was not retained");
    ensure!(
        plan.filters.get(&38).is_some_and(|groups| groups
            .iter()
            .any(|g| g.key == "filter.38.player.screen_InventoryScreen.when.enter"))
            && plan
                .filters
                .get(&63)
                .is_some_and(|groups| !groups.is_empty()),
        "missing instantiated filter markers from the full build"
    );
    let jar = bridge::package(&tools, &project, &[lib], "-checked-full")?;
    let source = std::fs::read_to_string(jar.with_extension("java"))?;
    ensure!(source.matches("Tick38::accept").count() == 1);
    ensure!(source.matches("Tick62::accept").count() == 1);
    ensure!(source.matches("Tick63::accept").count() == 1);
    ensure!(source.contains("Routes.compile(groups, 4, 15, 10, 12)"));
    Ok(())
}
