//! Compile a small mod-specific Java bridge and assemble a deterministic JAR.
//! Only a JDK and compile-time JARs are needed. Loom stays off the package path.
use crate::{
    native::{Library, Mod, Project},
    publication::{self, lock as publication_lock},
    tools::{Provided, Tools, platform, run, versions},
};
use anyhow::{Context, Result, ensure};
use cafebabe::ParseOptions;
use cargo_metadata::Package;
use fabric_codegen::usage::{self, Plan};
use heck::ToTitleCase;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Read,
    path::{Path, PathBuf},
};
use tempfile::tempdir_in;
use zip::ZipArchive;

mod client;
mod commands;
mod content;
mod datagen;
pub(crate) use datagen::INDEX as DATAGEN_INDEX;
mod filter_validation;
mod filters;
mod hooks;
mod jar;
mod javac;
mod manifest;
mod natives;
mod nested;
#[cfg(test)]
mod publication_tests;
mod relocated;
mod sections;
mod templates;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::{check_hook_archive, check_session_archive};

const TEMPLATE: &str = include_str!("../../../java/bridge/NativeBridge.java.in");
const INITIALIZERS: [(&str, &str, &str, &str); 4] = [
    (
        "main",
        "Main",
        "net.fabricmc.api.ModInitializer",
        "onInitialize",
    ),
    (
        "client",
        "Client",
        "net.fabricmc.api.ClientModInitializer",
        "onInitializeClient",
    ),
    (
        "server",
        "Server",
        "net.fabricmc.api.DedicatedServerModInitializer",
        "onInitializeServer",
    ),
    (
        "preLaunch",
        "PreLaunch",
        "net.fabricmc.loader.api.entrypoint.PreLaunchEntrypoint",
        "onPreLaunch",
    ),
];

fn metadata(m: &Mod, package: &Package, plan: &Plan) -> Result<Value> {
    ensure!(
        plan.includes("content.builtin_packs") == m.assets.has_builtin_packs(),
        "built-in pack declarations disagree with selected helpers"
    );
    ensure!(
        !m.assets.has_builtin_packs() || m.flags & 1 != 0,
        "built-in packs require common initialization"
    );

    ensure!(
        m.package == package.name.as_str(),
        "native library belongs to {}, expected {}",
        m.package,
        package.name
    );
    let versions = versions();
    let version = m
        .version
        .clone()
        .unwrap_or_else(|| package.version.to_string());
    let settings = &package.metadata["fabric"];
    let mut doc = json!({
        "schemaVersion":1,
        "id":m.id,
        "version":version,
        "name":m.name.clone().unwrap_or_else(||package.name.to_title_case()),
        "description":m.description.as_ref().or(package.description.as_ref()).cloned().unwrap_or_default(),
        "authors":package.authors,
        "environment":match m.flags & 7 {2=>"client",4=>"server",_=>"*"},
        "entrypoints":{},
        "depends":{
            "minecraft":versions["minecraft"],
            "fabricloader":format!(">={}",versions["loader"]),
            "fabric-api":format!(">={}",versions["fabric_api"]),
            "java":format!(">={}",versions["java"]),
        },
    });
    if let Some(license) = m.license.as_ref().or(package.license.as_ref()) {
        doc["license"] = json!(license);
    }
    let mut configs = Vec::new();
    if hooks::mixins(m) {
        configs.push(json!(hooks::config_name(m)));
    }
    if let Some(extra) = settings.get("mixins") {
        configs.extend(
            extra
                .as_array()
                .context("metadata.fabric.mixins must be an array")?
                .iter()
                .cloned(),
        );
    }
    if !configs.is_empty() {
        doc["mixins"] = json!(configs);
    }
    for field in [
        "authors",
        "contributors",
        "contact",
        "icon",
        "accessWidener",
        "custom",
        "breaks",
        "conflicts",
        "recommends",
        "suggests",
        "provides",
    ] {
        if let Some(value) = settings.get(field) {
            doc[field] = value.clone();
        }
    }
    nested::metadata(settings, &mut doc)?;
    if let Some(deps) = settings.get("depends") {
        for (key, value) in deps
            .as_object()
            .context("metadata.fabric.depends must be a table")?
        {
            ensure!(
                doc["depends"].get(key).is_none(),
                "cannot replace pinned dependency {key}"
            );
            doc["depends"][key] = value.clone();
        }
    }
    for (index, (key, suffix, _, _)) in INITIALIZERS.iter().enumerate() {
        if m.flags & (1 << index) != 0 {
            doc["entrypoints"][key] = json!([format!("{}.{}{}", m.namespace, m.class, suffix)]);
        }
    }
    if plan.includes("content.datagen") {
        ensure!(
            m.flags & 7 != 2,
            "fabric-datagen requires a server-compatible mod"
        );
        doc["entrypoints"]["fabric-datagen"] = json!([format!("{}.ServerPack", m.namespace)]);
    }
    // Preserve optional JVM-facing entrypoints (including custom mod APIs)
    // alongside the initializer traits inferred by the Rust compiler.
    if let Some(extra) = settings.get("java-entrypoints") {
        for (key, entries) in extra
            .as_object()
            .context("java-entrypoints must be a table")?
        {
            let mut combined = doc["entrypoints"][key]
                .as_array()
                .cloned()
                .unwrap_or_default();
            for class in entries
                .as_array()
                .context("expected a list of Java entrypoints")?
            {
                ensure!(
                    class.as_str().is_some_and(crate::hooks::class_name)
                        && !combined.contains(class),
                    "invalid or duplicate Java entrypoint {class}"
                );
                combined.push(class.clone());
            }
            doc["entrypoints"][key] = json!(combined);
        }
    }
    Ok(doc)
}

fn game_data(plan: &Plan) -> String {
    let inventory = plan.includes("snapshot.Inventory");
    let stack = plan.includes("snapshot.ItemStack");
    selected(
        include_str!("../../../java/bridge/GameData.java.in"),
        |key| match key {
            "sound" => plan.includes("client.sound.play.v1"),
            "keys" => plan.includes("client.keys"),
            "items" => plan.includes("table.items"),
            "blocks" => plan.includes("table.blocks"),
            "snapshots" => plan.snapshots(),
            "inventory" => inventory,
            "stack" => stack,
            "stack_only" => stack && !inventory,
            "field.item" => plan.snapshot_ids(),
            column if usage::STACK_FIELDS.contains(&column) => plan.includes(column),
            _ => panic!("unknown Java data helper {key}"),
        },
    )
}

/// Process conditional sections in framework templates only.
fn selected(template: &str, enabled: impl Fn(&str) -> bool) -> String {
    let mut visible = vec![true];
    let mut source = String::new();
    for line in template.lines() {
        if let Some(key) = line.trim().strip_prefix("// @if ") {
            visible.push(enabled(key) && visible.last() == Some(&true));
        } else if line.trim() == "// @end" {
            assert!(visible.len() > 1, "unexpected Java template @end");
            visible.pop();
        } else if visible.last() == Some(&true) {
            source.push_str(line);
            source.push('\n');
        }
    }
    assert_eq!(visible, [true], "unbalanced Java template");
    source
}

fn adapters(plan: &Plan) -> String {
    let interaction = if plan.includes("type.InteractionResult") {
        include_str!("../../../java/bridge/Interaction.java.in")
    } else {
        ""
    };
    if plan.events.is_empty() {
        return interaction.to_owned();
    }
    let mut routes = Vec::new();
    let mut classes = Vec::new();
    for (client, side) in [(true, "Client"), (false, "Server")] {
        let mut ids = vec![];
        let mut cases = vec![];
        let mut ticks = vec![];
        let screens = if client {
            fabric_codegen::screen_adapters(plan, &mut ticks)
        } else {
            BTreeMap::new()
        };
        let models = if client {
            fabric_codegen::model_adapters(plan, &mut ticks)
        } else {
            BTreeMap::new()
        };
        for event in plan.events.iter().filter(|e| e.client == client) {
            let id = event.id;
            ids.push(id.to_string());
            if let Some(bit) = models.get(&id) {
                cases.push(format!("                case {id} -> enableModel({bit});"));
            } else if let Some(bit) = screens.get(&id) {
                cases.push(format!("                case {id} -> enableScreen({bit});"));
            } else if plan.held_interactions()
                && let Some(flag) = event.held_observer_flag()
            {
                cases.push(format!(
                    "                case {id} -> Held.observers |= {flag};"
                ));
            } else if plan.decorates_chat()
                && let Some(flag) = event.decoration_observer_flag()
            {
                cases.push(format!(
                    "                case {id} -> Decorators.observers |= {flag};"
                ));
            } else if event.command_registration() && plan.includes("server.commands") {
                cases.push(format!(
                    "                case {id} -> ServerCommands.observeRegistration();"
                ));
            } else if let Some(groups) = plan.filters.get(&id) {
                if fabric_codegen::filters::supports_interaction(event) {
                    let action = fabric_codegen::interaction_adapter(event, plan.layout, groups);
                    cases.push(format!("                {action}"));
                } else {
                    let admission = plan
                        .admission()
                        .find_map(|(event, base)| (event == id).then_some(base));
                    ticks.push(filters::tick(event, groups, plan.layout, admission));
                    cases.push(format!("                case {id} -> Tick{id}.install();"));
                }
            } else {
                cases.push(format!(
                    "                {}",
                    if plan.scoped_ticks() {
                        fabric_codegen::session_adapter(event, plan.layout)
                    } else {
                        fabric_codegen::adapter(event, plan.layout)
                    }
                ));
            }
        }
        if client && let Some(join) = &plan.session_join {
            ids.push(join.id.to_string());
            cases.push(format!(
                "                {}",
                fabric_codegen::join_adapter(join, plan.layout, true)
            ));
        }
        if ids.is_empty() {
            continue;
        }
        routes.push(format!(
            "                    case {} -> {side}Adapters.install(id);",
            ids.join(", ")
        ));
        classes.push(
            include_str!("../../../java/bridge/Adapters.java.in")
                .replace("@SIDE@", side)
                .replace("@TICKS@", &ticks.join("\n"))
                .replace("@CASES@", &cases.join("\n")),
        );
    }
    if let Some(event) = plan.command_registration() {
        // One JNI call serves both the ordered observers and catalog snapshot.
        // Keep the command-only adapter free of event calls and client classes.
        let id = event.id;
        let objects = ", null".repeat(plan.layout.objects - 3);
        let scalars = ", 0L".repeat(plan.layout.scalars - 1);
        classes.push(format!(
            "    static void commandRegistration(Object dispatcher, Object context, int selection, Object catalog) {{\n        fire({id}, dispatcher, context, catalog{objects}, selection{scalars});\n    }}"
        ));
    }
    let words = plan
        .events
        .iter()
        .chain(plan.session_join.as_deref())
        .map(|e| e.id / 32)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>();
    let mut params = vec!["int id".to_owned()];
    let mut args = vec!["id".to_owned()];
    for (ty, prefix, count) in [
        ("Object", "obj", plan.layout.objects),
        ("long", "bits", plan.layout.scalars),
    ] {
        for i in 0..count {
            params.push(format!("{ty} {prefix}{i}"));
            args.push(format!("{prefix}{i}"));
        }
    }
    let masks = if filters::uses_routes(plan) {
        selected(include_str!("../../../java/bridge/Routes.java.in"), |key| {
            assert_eq!(key, "held");
            plan.held_interactions()
        })
    } else {
        String::new()
    };
    let eligibility = if plan.filters.is_empty() {
        String::new()
    } else {
        selected(
            include_str!("../../../java/bridge/Eligibility.java.in"),
            |key| match key {
                "ticks" => filters::uses_contexts(plan),
                "sessions" => plan.scoped_ticks(),
                _ => panic!("unknown eligibility helper {key}"),
            },
        )
        .replace("@PUBLICATION_WORDS@", &plan.publication_words().to_string())
    };
    let scoped = plan.scoped_ticks();
    selected(include_str!("../../../java/bridge/Events.java.in"), |key| {
        assert_eq!(key, "sessions");
        scoped
    })
    .replace(
        "@SESSION_PARAMETER@",
        if scoped { ", long session" } else { "" },
    )
    .replace("@SESSION_ARGUMENT@", if scoped { ", session" } else { "" })
    .replace("@ELIGIBILITY@", &eligibility)
    .replace("@PARAMETERS@", &params.join(", "))
    .replace("@ARGUMENTS@", &args.join(", "))
    .replace("@INTERACTION@", interaction)
    .replace("@MASKS@", &masks)
    .replace("@WORDS@", &words.join(", "))
    .replace("@ROUTES@", &routes.join("\n"))
    .replace("@ADAPTERS@", &classes.join("\n"))
}

fn bridge(m: &Mod, libs: &[Library], plan: &Plan) -> Result<String> {
    let mut source = TEMPLATE
        .replace("@PACKAGE@", &m.namespace)
        .replace("@ID@", &m.id)
        .replace("@SYMBOL@", &m.symbol)
        .replace("@FLAGS@", &m.flags.to_string());
    let mut platforms = Vec::new();
    let mut cases = String::new();
    for lib in libs {
        let platform = &lib.platform;
        platforms.push(platform.as_str());
        cases.push_str(&format!(
            "            case \"{platform}\" -> Library.open(\"/{}\", \"/{}\");\n",
            natives::library_path(lib),
            natives::checksum_path(lib)
        ));
    }
    source = source
        .replace("@LIBRARIES@", cases.trim_end())
        .replace("@PLATFORMS@", &platforms.join(", "));
    let install = if plan.events.is_empty() {
        "if (requested != 0) throw new LinkageError(\"Unexpected subscription\");"
    } else {
        "install(requested);"
    };
    let held = if plan.held_interactions() {
        let hooks = plan
            .events
            .iter()
            .filter_map(|event| {
                fabric_codegen::held_lifecycle(event, Some(plan.layout), plan.decorates_chat())
            })
            .chain(plan.held_cleanup.iter().filter_map(|event| {
                fabric_codegen::held_lifecycle(event, None, plan.decorates_chat())
            }))
            .collect::<Vec<_>>();
        ensure!(
            hooks.len() == 4,
            "expected all held-item invalidation endpoints"
        );
        let slots = plan
            .filters
            .values()
            .flatten()
            .filter_map(|group| group.interaction?.held)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|slot| slot.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        include_str!("../../../java/bridge/Held.java.in")
            .replace("@HELD_SLOTS@", &slots)
            .replace("@INVALIDATE@", &hooks.join("\n            "))
    } else {
        String::new()
    };
    let mut install = if held.is_empty() {
        install.to_owned()
    } else {
        format!("Held.install();\n            {install}")
    };
    let decorators = if plan.decorates_chat() {
        let hooks = plan
            .events
            .iter()
            .filter_map(|event| {
                fabric_codegen::decoration_lifecycle(
                    event,
                    Some(plan.layout),
                    plan.held_interactions(),
                )
            })
            .chain(plan.decoration_hooks.iter().filter_map(|event| {
                fabric_codegen::decoration_lifecycle(event, None, plan.held_interactions())
            }))
            .collect::<Vec<_>>();
        ensure!(
            hooks.len() == if plan.held_interactions() { 1 } else { 2 },
            "incomplete chat decorator lifecycle"
        );
        install.insert_str(0, "Decorators.install();\n            ");
        include_str!("../../../java/bridge/Decorators.java.in")
            .replace("@HOOKS@", &hooks.join("\n            "))
    } else {
        String::new()
    };
    if plan.includes("content.registry_tables") {
        install.insert_str(0, "if (kind == 1) ContentTables.install();\n            ");
    }
    if plan.includes("content.creative_tabs") && !content::combined_tabs(plan) {
        install.insert_str(0, "if (kind == 1) ContentTabs.install();\n            ");
    }
    if plan.includes("content.custom_fluids") {
        install.insert_str(0, "if (kind == 1) ContentFluids.install();\n            ");
    }
    if plan.includes("content.item_fluids") {
        install.insert_str(
            0,
            "if (kind == 1) ContentItemFluids.install();\n            ",
        );
    }
    if plan.includes("content.items") {
        install.insert_str(0, "if (kind == 1) ContentItems.install();\n            ");
    }
    if plan.includes("content.providers") {
        install.insert_str(
            0,
            "if (kind == 1) ContentProviders.install();\n            ",
        );
    }
    let storage = if plan.includes("content.storage_access") {
        selected(
            include_str!("../../../java/bridge/content/FluidMethods.java.in"),
            |key| plan.includes(key),
        )
    } else {
        String::new()
    };
    let lookups = selected(
        include_str!("../../../java/bridge/content/LookupMethods.java.in"),
        |key| plan.includes(key),
    );
    let mut components = if plan.includes("content.components") {
        install.insert_str(
            0,
            "if (kind == 1) ContentComponents.install();\n            ",
        );
        selected(
            include_str!("../../../java/bridge/content/ComponentMethods.java.in"),
            |key| plan.includes(key),
        )
    } else {
        String::new()
    };
    if plan.includes("content.biome_features") {
        install.insert_str(0, "if (kind == 1) ContentFeatures.install();\n            ");
    }
    if plan.includes("content.attribute_instances") || plan.includes("content.attributes.base.v1") {
        components.push_str(&selected(
            include_str!("../../../java/bridge/content/AttributeMethods.java.in"),
            |key| plan.includes(key),
        ));
    }
    let attachments = if plan.includes("content.attachments") {
        install.insert_str(
            0,
            "if (kind == 1) ContentAttachments.install();\n            ",
        );
        selected(
            include_str!("../../../java/bridge/content/AttachmentMethods.java.in"),
            |key| plan.includes(key),
        )
    } else {
        String::new()
    };
    let tags = selected(
        include_str!("../../../java/bridge/content/TagMethods.java.in"),
        |key| plan.includes(key),
    );
    if plan.includes("protocol.install") {
        install.insert_str(
            0,
            "if (kind == 1) ContentProtocols.install();\n            ",
        );
    }
    let protocols = selected(
        include_str!("../../../java/bridge/content/ProtocolMethods.java.in"),
        |key| plan.includes(key),
    );
    let data = selected(
        include_str!("../../../java/bridge/content/ServerData.java.in"),
        |key| plan.includes(key),
    );
    let rules = if plan.includes("content.rules") {
        install.insert_str(0, "if (kind == 1) ContentRules.install();\n            ");
        selected(
            include_str!("../../../java/bridge/content/RuleMethods.java.in"),
            |key| plan.includes(key),
        )
    } else {
        String::new()
    };
    let menus = if plan.includes("content.menus") {
        install.insert_str(0, "if (kind == 1) ContentMenus.install();\n            ");
        selected(
            include_str!("../../../java/bridge/content/MenuMethods.java.in"),
            |key| plan.includes(key),
        )
    } else {
        String::new()
    };
    if plan.includes("content.blocks") {
        // Block items resolve their same-ID block before creating the item.
        install.insert_str(0, "if (kind == 1) ContentBlocks.install();\n            ");
    }
    if plan.includes("content.mobs") {
        // Spawn eggs need an installed entity type when their properties are built.
        install.insert_str(0, "if (kind == 1) ContentMobs.install();\n            ");
    }
    if plan.includes("content.builtin_packs") {
        install.insert_str(0, "if (kind == 1) ContentPacks.install();\n            ");
    }
    if plan.includes("content.registry_sync") {
        // Subscribe before the first registry write, including our own mobs.
        install.insert_str(0, "if (kind == 1) ContentSync.install();\n            ");
    }
    if plan.includes("server.commands") {
        install.push_str("\n            if (commandDispatch(null, 0, \"\", \"\") != 0) ServerCommands.install();");
    }
    if plan.includes("server.play") {
        install.push_str("\n            if (kind == 1) playDispatch(null, -1, 0L, null);");
    }
    if plan.includes("client.play") {
        install.push_str("\n            if (kind == 2) playDispatch(null, -2, 0L, null);");
    }
    let callbacks = server_callbacks(plan);
    let player_context = selected(
        include_str!("../../../java/bridge/ServerPlayerContext.java.in"),
        |key| plan.includes(key),
    );
    Ok(source
        .replace("@INSTALL@", &install)
        .replace("@COMMANDS@", &format!("{callbacks}\n{player_context}"))
        .replace("@EVENTS@", &adapters(plan))
        .replace(
            "@HELPERS@",
            &format!(
                "{}{storage}{lookups}{components}{attachments}{tags}{protocols}{data}{rules}{menus}{held}{decorators}",
                game_data(plan)
            ),
        )
        .replace("@REFLECTION@", &hooks::reflection(m, plan)?))
}

fn server_callbacks(plan: &Plan) -> String {
    selected(
        include_str!("../../../java/bridge/ServerCallbacks.java.in"),
        |key| match key {
            "direct" => !plan.server_revisions(),
            "revisions" => plan.server_revisions(),
            _ => plan.includes(key),
        },
    )
}

fn prepare_java(
    tools: &Tools,
    package: &Package,
    m: &Mod,
    libs: &[Library],
    tmp: &Path,
    plan: &Plan,
    nested: Vec<PathBuf>,
) -> Result<(javac::Inputs, Provided)> {
    let classes = tmp.join("classes");
    fs::create_dir_all(&classes)?;
    let native = tmp.join("NativeBridge.java");
    let body = bridge(m, libs, plan)?;
    templates::check("NativeBridge", &body)?;
    fs::write(&native, body)?;
    let mut javac = tools.java("javac")?;
    let sources = hooks::java_sources(package, tmp, &mut javac)?;
    let provided = tools.java_provided(
        &package.metadata["fabric"],
        sources,
        needs_netty(plan),
        &provided_groups(plan),
        &nested,
    )?;
    let mut cp = if hooks::mixins(m) || sources {
        tools.classpath()?
    } else {
        tools.bridge_classpath(plan, m.hooks.values().any(crate::hooks::Hook::is_event))?
    };
    if hooks::mixins(m) || sources {
        hooks::add_classpath(tools, &mut cp)?;
    }
    if m.vulkan {
        cp.extend(tools.vulkan_classpath()?);
    }
    if relocated::enabled(&package.metadata["fabric"]) {
        // Check the supplied bytecode against the base classpath too,
        // including mods without java-provided runtime groups.
        tools.check_relocation(&cp, &nested)?;
    }
    cp.extend_from_slice(&provided.paths);
    cp.extend(nested);
    javac
        .args([
            "--release",
            versions()["java"],
            "-proc:none",
            "-encoding",
            "UTF-8",
            "-g:none",
            "-Xlint:all,-classfile",
            "-Werror",
            "-d",
        ])
        .arg(&classes)
        .arg("-classpath")
        .arg(env::join_paths(&cp)?)
        .arg(native);
    for (index, (_, suffix, interface, method)) in INITIALIZERS.iter().enumerate() {
        let kind = 1 << index;
        if m.flags & kind == 0 {
            continue;
        }
        let class = format!("{}{suffix}", m.class);
        let menu_setup = if kind == 2 && plan.includes("content.menus") {
            " ContentMenuScreens.install();"
        } else {
            ""
        };
        let fluid_setup = if kind == 2 && plan.includes("content.custom_fluids") {
            " ContentFluidModels.install();"
        } else {
            ""
        };
        let renderer_setup = if kind == 2 && plan.includes("content.mob_render") {
            " ContentRenderers.install();"
        } else {
            ""
        };
        let key_setup = if kind == 2 && plan.includes("client.keys") {
            " ClientKeys.install();"
        } else {
            ""
        };
        let client_setup = if kind == 2 && m.client.needs_hooks() {
            " ClientHooks.install();"
        } else {
            ""
        };
        let path = tmp.join(format!("{class}.java"));
        fs::write(
            &path,
            format!(
                "package {};\npublic final class {class} implements {interface} {{\n    @Override public void {method}() {{ NativeBridge.initialize({kind});{key_setup}{menu_setup}{fluid_setup}{renderer_setup}{client_setup} }}\n}}\n",
                m.namespace
            ),
        )?;
        javac.arg(path);
    }
    datagen::compile(m, plan, tmp, &mut javac)?;
    client::compile(m, plan, tmp, &mut javac)?;
    commands::compile(m, plan, tmp, &mut javac)?;
    content::compile(m, plan, tmp, &mut javac)?;
    sections::compile(m, plan, tmp, &mut javac)?;
    hooks::compile(m, tmp, &mut javac, &cp)?;
    Ok((javac::Inputs::collect(tools, javac, tmp, &cp)?, provided))
}

// Javac resolves each listener's complete SAM descriptor, including
// GameProfile even for lambdas whose sender argument is unused.
fn provided_groups(plan: &Plan) -> Vec<&'static str> {
    let mut groups = Vec::new();
    if needs_authlib(plan) {
        groups.push("authlib");
    }
    if plan.includes("content.builtin_packs") {
        groups.push("fabric-resource-loader");
    }
    if plan.includes("content.datagen") {
        groups.extend(["fabric-datagen", "guava"]);
    } else if plan.includes("content.copper_collection") {
        // HoneycombItem.WAXABLES exposes the game's BiMap in its public signature.
        groups.push("guava");
    }
    groups
}

#[test]
fn wax_table_validation_uses_the_game_classpath_only_for_families() -> Result<()> {
    use fabric_codegen::usage::{Mode, Selection};
    for (markers, expected) in [
        (vec![], vec![]),
        (vec!["waxing", "oxidation", "static_path"], vec![]),
        (vec!["copper_collection"], vec!["guava"]),
        (vec!["builtin_packs"], vec!["fabric-resource-loader"]),
        (
            vec!["builtin_packs", "copper_collection", "datagen"],
            vec!["fabric-resource-loader", "fabric-datagen", "guava"],
        ),
        (
            vec!["copper_collection", "datagen"],
            vec!["fabric-datagen", "guava"],
        ),
    ] {
        let keys = markers
            .iter()
            .map(|marker| format!("content.{marker}"))
            .collect();
        let plan = Selection::new(Mode::Selected, keys).plan()?;
        assert_eq!(provided_groups(&plan), expected);
    }
    Ok(())
}

fn needs_authlib(plan: &Plan) -> bool {
    plan.adapter_events()
        .any(|event| event.args.iter().any(|arg| arg.ty == "GameProfile"))
}

#[test]
fn authlib_is_only_needed_for_profile_bearing_adapters() -> Result<()> {
    use fabric_codegen::usage::{Mode, Selection};
    for (mode, event, expected) in [
        (
            Mode::Selected,
            "ClientReceiveMessageEvents.ALLOW_CHAT",
            true,
        ),
        (
            Mode::Selected,
            "ClientReceiveMessageEvents.CHAT_CANCELED",
            true,
        ),
        (Mode::Selected, "ClientReceiveMessageEvents.CHAT", true),
        (
            Mode::Selected,
            "ClientReceiveMessageEvents.ALLOW_GAME",
            false,
        ),
        (
            Mode::Selected,
            "ServerboundPlayChannelEvents.REGISTER",
            false,
        ),
        (Mode::Full, "ClientReceiveMessageEvents.ALLOW_GAME", true),
    ] {
        let plan = Selection::new(mode, [format!("event.{event}")].into()).plan()?;
        assert_eq!(needs_authlib(&plan), expected, "{mode:?} {event}");
    }
    Ok(())
}

// Stack component codecs, menu and play payloads and biome invalidations use ByteBuf.
// Minecraft provides these Netty libraries at runtime.
fn needs_netty(plan: &Plan) -> bool {
    plan.includes("content.menus")
        || plan.includes("content.components")
        || plan.includes("server.play")
        || plan.includes("client.neighborhood")
}

fn resources(root: &Path, dir: &Path, files: &mut BTreeMap<String, Cow<'_, [u8]>>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            resources(root, &path, files)?;
        } else {
            ensure!(
                kind.is_file(),
                "unexpected non-file resource {}",
                path.display()
            );
            let key = path
                .strip_prefix(root)?
                .to_str()
                .context("non-UTF8 resource")?
                .replace('\\', "/");
            ensure!(
                !key.starts_with("natives/")
                    && !key.starts_with("META-INF/")
                    && !key.eq_ignore_ascii_case(manifest::PATH)
                    && key != "fabric.mod.json"
                    && !key.ends_with(".class"),
                "reserved resource {key}"
            );
            ensure!(
                !key.split('/').any(|part| matches!(part, "" | "." | "..")),
                "invalid resource path {key}"
            );
            ensure!(!files.contains_key(&key), "duplicate resource {key}");
            files.insert(key, Cow::Owned(fs::read(path)?));
        }
    }
    Ok(())
}

pub fn package(
    tools: &Tools,
    project: &Project,
    libs: &[Library],
    suffix: &str,
) -> Result<PathBuf> {
    let first = libs.first().context("no native libraries")?;
    let m = &first.metadata;
    let compilation = first
        .compilation
        .as_ref()
        .context("missing build provenance")?;
    ensure!(
        libs.iter()
            .all(|lib| lib.compilation.as_ref() == Some(compilation)),
        "platforms disagree on build profile or CPU mode"
    );
    ensure!(
        libs.iter().all(|l| &l.metadata == m),
        "platforms disagree on metadata, initializer traits or binding usage. Align target-specific code or use --full-api on all targets"
    );
    let selection = m.selection()?;
    let plan = selection.plan()?;
    ensure!(!plan.probing(), "cannot package a discovery library");
    let info = metadata(m, &project.package, &plan)?;
    let artifact = m
        .artifact
        .as_deref()
        .unwrap_or(project.package.name.as_str());
    let version = info["version"].as_str().context("missing version")?;
    for component in [artifact, version] {
        ensure!(
            !component.is_empty()
                && component
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".+_-".contains(&b)),
            "invalid JAR filename component {component}"
        );
    }
    fs::create_dir_all(&project.target)?;
    let tmp = tempdir_in(&project.target)?;
    let mut files = BTreeMap::new();
    let mut modules = nested::package(&project.package, &m.id, tmp.path(), &mut files)?;
    let settings = &project.package.metadata["fabric"];
    let classes = hooks::class_directory(&project.package)?;
    if let Some(dir) = &classes {
        hooks::classes(dir, dir, &mut files)?;
    }
    relocated::package(tools, settings, &mut files)?;
    if classes.is_some() || relocated::enabled(settings) {
        modules.push(javac::stage_classes(tmp.path(), &files)?);
    }
    let (mut java, provided) =
        prepare_java(tools, &project.package, m, libs, tmp.path(), &plan, modules)?;
    let output = project
        .target
        .join(format!("{artifact}-{version}{suffix}.jar"));
    // Only serialize competing publishers of the same mod variant. Keep the
    // lock outside the JAR in a stable location across atomic replacements.
    let _publication = publication_lock(&output)?;
    let variant =
        (libs.len() == 1 && project.compiler.profile.is_none()).then_some(javac::Variant {
            platform: &first.platform,
            suffix,
        });
    let javac::Compiled {
        classes,
        previous,
        source_hash,
    } = java.compile(&output, &files, variant)?;
    let generated_classes = javac::generated_classes(&classes);
    for (name, bytes) in classes {
        ensure!(
            files.insert(name.clone(), bytes).is_none(),
            "duplicate Java class {name}"
        );
    }
    let prefix = m.namespace.replace('.', "/");
    provided.check_output(files.keys())?;
    filter_validation::server_guards(&plan, |name| {
        Ok(Cow::Borrowed(
            files
                .get(name)
                .context("missing predicate bytecode")?
                .as_ref(),
        ))
    })?;
    if hooks::mixins(m) {
        files.insert(
            hooks::config_name(m),
            Cow::Owned(serde_json::to_vec_pretty(&hooks::config(m))?),
        );
    }
    let mut natives = natives::Resources::default();
    for lib in libs {
        natives.add(lib)?;
        files.insert(
            natives::library_path(lib),
            Cow::Borrowed(lib.bytes.as_slice()),
        );
    }
    for (name, hash) in &natives.checksums {
        files.insert(name.clone(), Cow::Borrowed(hash));
    }
    let crate_dir = project
        .package
        .manifest_path
        .parent()
        .context("missing crate directory")?
        .as_std_path();
    let assets = crate_dir.join("resources");
    if assets.is_dir() {
        ensure!(!assets.is_symlink(), "resources must be a local directory");
        resources(&assets, &assets, &mut files)?;
    }
    hooks::resources(&project.package, &info, &mut files)?;
    m.assets.package(&mut files)?;
    datagen::package(m, &plan, &mut files)?;
    if let Some(icon) = info["icon"].as_str() {
        ensure!(files.contains_key(icon), "missing resources/{icon}");
    }
    files.insert(
        "fabric.mod.json".into(),
        Cow::Owned(serde_json::to_vec_pretty(&info)?),
    );
    let class = files
        .get(&format!("{prefix}/NativeBridge.class"))
        .context("missing compiled Java bridge")?;
    check_native_resources(class, &prefix, &natives, &plan, None)?;
    commands::check(
        files
            .get(&format!("{prefix}/ServerCommands.class"))
            .map(AsRef::as_ref),
        &prefix,
        &plan,
        files.contains_key(&format!("{prefix}/ServerCommands$PlaySession.class")),
    )?;
    let headers = manifest::encode(&project.package.metadata["fabric"], |path| {
        files.contains_key(path)
    })?;
    let dir = usage::prepare(&project.target.join("bindings/generated"), selection)?;
    let report = output.with_extension("bindings.json");
    let mut result = serde_json::to_value(&plan)?;
    let adapters = output.with_extension("sources.zip");
    let mut pending = publication::Pending::default();
    let archive_hash = java.stage_archive(&mut pending, &adapters, source_hash)?;
    result["compilation"] = json!(compilation);
    result["javac_sha256"] = json!(java.fingerprint);
    result["generated_classes"] = json!(generated_classes);
    let resources = m.assets.paths();
    if !resources.is_empty() {
        result["generated_resources"] = json!(resources);
    }
    result["sources"] = json!({
        "adapters":adapters.strip_prefix(&project.target)?,
        "sha256":archive_hash,
        "bindings":dir.join("bindings.rs").strip_prefix(&project.target)?,
        "bridge":output.with_extension("java").strip_prefix(&project.target)?,
    });
    if plan.includes("server.context") {
        let source = output.with_extension("commands.java");
        pending.write(
            &source,
            &fs::read(tmp.path().join(&prefix).join("ServerCommands.java"))?,
        )?;
        result["sources"]["commands"] = json!(source.strip_prefix(&project.target)?);
    }
    result["build"] = serde_json::to_value(&project.compiler)?;
    let hooks = m
        .hooks
        .iter()
        .filter(|(id, h)| {
            h.action != "reflect" || plan.full() || plan.includes(&format!("reflect.{id}"))
        })
        .map(|(id, h)| {
            let mut entry =
                json!({"id":id,"function":h.function,"action":h.action,"signature":h.signature});
            entry["jvm"] = hooks::entrypoint(m, id, h);
            if h.panama() {
                entry["abi"] = json!("panama");
                if let Some(name) = h.segment_name() {
                    entry["segments"] = json!({"name": name, "signature": h.segment_descriptor()});
                }
                if let Some(writes) = h.options.get("writes") {
                    entry["writes"] = json!(
                        writes
                            .split(',')
                            .filter_map(|s| s.parse::<usize>().ok())
                            .collect::<Vec<_>>()
                    );
                }
            }
            entry
        })
        .collect::<Vec<_>>();
    result["hooks"] = json!(hooks);
    result["platforms"] = json!(libs.iter().map(|lib| &lib.platform).collect::<Vec<_>>());
    pending.write(
        &output.with_extension("java"),
        &fs::read(tmp.path().join("NativeBridge.java"))?,
    )?;
    let hash = jar::stage(&mut pending, &output, &headers, &files, previous)?;
    result["jar_sha256"] = json!(hash);
    // A receipt is valid only once its referenced output has been published.
    pending.write(&report, &serde_json::to_vec_pretty(&result)?)?;
    pending.commit()?;
    println!(
        "Retained {} events, {} JNI members. See {}",
        plan.adapter_events().count(),
        plan.retained
            .keys()
            .filter(|key| key.starts_with("method."))
            .count(),
        report.display()
    );
    println!("Packaged {}", output.display());
    Ok(output)
}

fn dispatch_descriptor(plan: &Plan) -> String {
    let layout = plan.layout;
    format!(
        "(I{}{})I",
        "Ljava/lang/Object;".repeat(layout.objects),
        "J".repeat(layout.scalars + usize::from(plan.scoped_ticks()))
    )
}

/// Read the same resource names and SHA-256 values that javac embedded in
/// NativeBridge. The JVM may use a warm cache or only load one platform.
fn check_native_resources(
    class: &[u8],
    prefix: &str,
    natives: &natives::Resources,
    plan: &Plan,
    archive: Option<&mut ZipArchive<fs::File>>,
) -> Result<()> {
    let bridge =
        cafebabe::parse_class_with_options(class, ParseOptions::default().parse_bytecode(false))?;
    ensure!(
        *bridge.this_class == format!("{prefix}/NativeBridge"),
        "wrong Java bridge class"
    );
    let dispatch = dispatch_descriptor(plan);
    let revisions = plan.server_revisions();
    for (name, required, descriptor) in [
        ("initialize", true, "(I)V"),
        ("dispatch", !plan.events.is_empty(), dispatch.as_str()),
        ("dispatchCounts", !plan.filters.is_empty(), "()J"),
        ("dispatchGroups", !plan.filters.is_empty(), "(I)[I"),
        (
            "playDispatch",
            plan.includes("server.play"),
            "(Ljava/lang/Object;IJ[B)V",
        ),
        (
            "playDispatchWithEvents",
            revisions && plan.includes("server.play"),
            "(Ljava/lang/Object;IJ[B)I",
        ),
        ("registerClientPlay", plan.includes("client.play"), "(I)V"),
        (
            "clientPlayConnection",
            plan.includes("client.play"),
            "(Ljava/lang/Object;I)J",
        ),
        (
            "sendClientPlay",
            plan.includes("client.play"),
            "(Ljava/lang/Object;IJ[B)Z",
        ),
        (
            "registerPlayCodecs",
            plan.includes("client.play"),
            "(ILjava/lang/String;IILjava/lang/String;)Z",
        ),
        (
            "registerPlay",
            plan.includes("server.play"),
            "(ILjava/lang/String;IILjava/lang/String;)Z",
        ),
        (
            "commandDispatch",
            plan.includes("server.commands"),
            "(Ljava/lang/Object;ILjava/lang/String;Ljava/lang/String;)I",
        ),
        (
            "commandRegistration",
            plan.command_registration().is_some(),
            "(Ljava/lang/Object;Ljava/lang/Object;ILjava/lang/Object;)V",
        ),
        (
            "commandDispatchWithEvents",
            revisions && plan.includes("server.commands"),
            "(Ljava/lang/Object;ILjava/lang/String;Ljava/lang/String;)J",
        ),
        (
            "playerCommandSource",
            plan.includes("server.player_context"),
            "(Ljava/lang/Object;)Ljava/lang/Object;",
        ),
        (
            "playSound",
            plan.includes("client.sound.play.v1"),
            "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;FF)I",
        ),
        (
            "queryKey",
            plan.includes("client.keys"),
            "(Ljava/lang/Object;III)Z",
        ),
        ("itemKeys", plan.includes("table.items"), "()[B"),
        ("blockKeys", plan.includes("table.blocks"), "()[B"),
        (
            "storageHand",
            plan.includes("content.storage_hand"),
            "(Ljava/lang/Object;IIIIILjava/lang/String;JIZ)J",
        ),
        (
            "storageSnapshot",
            plan.includes("content.storage_read"),
            "(Ljava/lang/Object;IIIIILjava/lang/String;)[B",
        ),
        (
            "storageTransfer",
            plan.includes("content.storage_write"),
            "(Ljava/lang/Object;IIIIILjava/lang/String;JIIIIII)J",
        ),
        (
            "landPathAt",
            plan.includes("content.path_read"),
            "(Ljava/lang/Object;IIIZ)I",
        ),
        (
            "fireOdds",
            plan.includes("content.fire_read"),
            "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;)[I",
        ),
        (
            "emitGameEvent",
            plan.includes("content.game_event.emit.v1"),
            "(Ljava/lang/Object;Ljava/lang/String;III)I",
        ),
        (
            "blockRenderData",
            plan.includes("content.render_read"),
            "(Ljava/lang/Object;III)J",
        ),
        (
            "biomeId",
            plan.includes("content.biome_read"),
            "(Ljava/lang/Object;III)Ljava/lang/String;",
        ),
        (
            "blockLookup",
            plan.includes("content.block_lookup"),
            "(Ljava/lang/Object;Ljava/lang/String;IIII)J",
        ),
        (
            "entityLookup",
            plan.includes("content.entity_lookup"),
            "(Ljava/lang/Object;Ljava/lang/String;I)J",
        ),
        (
            "componentRead",
            plan.includes("content.component_read"),
            "(Ljava/lang/Object;I)J",
        ),
        (
            "attributeBase",
            plan.includes("content.attributes.base.v1"),
            "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;D)Z",
        ),
        (
            "attributeModifier",
            plan.includes("content.attribute_instances"),
            "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;DIZ)Z",
        ),
        (
            "componentDefault",
            plan.includes("content.components.default.v1"),
            "(Ljava/lang/Object;Ljava/lang/String;IJ)Z",
        ),
        (
            "componentWrite",
            plan.includes("content.components.set.v1"),
            "(Ljava/lang/Object;ILjava/lang/Object;IJ)J",
        ),
        (
            "attachmentWatch",
            plan.includes("content.attachments.observe.v1"),
            "(Ljava/lang/Object;IZ)I",
        ),
        (
            "attachmentRead",
            plan.includes("content.attachment_read"),
            "(Ljava/lang/Object;I)J",
        ),
        (
            "attachmentWrite",
            plan.includes("content.attachments.set.v1"),
            "(Ljava/lang/Object;IJ)J",
        ),
        (
            "inTag",
            plan.includes("content.tag_access"),
            "(Ljava/lang/Object;ILjava/lang/String;Ljava/lang/String;)Z",
        ),
        (
            "matchesTag",
            plan.includes("content.tag_access"),
            "(Lnet/minecraft/core/Registry;Lnet/minecraft/resources/Identifier;Lnet/minecraft/resources/Identifier;)Z",
        ),
        (
            "remoteVersion",
            plan.includes("protocol.version"),
            "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;",
        ),
        (
            "remoteProtocols",
            plan.includes("protocol.remote"),
            "(Ljava/lang/Object;)[B",
        ),
        ("localProtocols", plan.includes("protocol.all"), "()[B"),
        (
            "localProtocol",
            plan.includes("protocol.get"),
            "(Ljava/lang/String;)[B",
        ),
        (
            "serverData",
            plan.includes("content.server_data"),
            "(Ljava/lang/Object;Ljava/lang/String;)[B",
        ),
        (
            "ruleRead",
            plan.includes("content.rule_read"),
            "(Ljava/lang/Object;I)I",
        ),
        (
            "ruleWrite",
            plan.includes("content.rules.set.v1"),
            "(Ljava/lang/Object;II)V",
        ),
        (
            "openMenu",
            plan.includes("content.menus.open.v1"),
            "(Ljava/lang/Object;Ljava/lang/String;I)Z",
        ),
        (
            "menuPayload",
            plan.includes("content.menu_payload"),
            "(Ljava/lang/Object;Ljava/lang/String;)J",
        ),
        (
            "menuSlot",
            plan.includes("content.menu_slot"),
            "(Ljava/lang/Object;Ljava/lang/String;I)[B",
        ),
        ("stackData", plan.snapshots(), "(Ljava/lang/Object;)[B"),
    ] {
        use cafebabe::MethodAccessFlags as Method;
        let mut methods = bridge.methods.iter().filter(|m| *m.name == *name);
        let present = methods.next();
        ensure!(
            present.is_some() == required && methods.next().is_none(),
            "unexpected or missing Java method {name}"
        );
        if let Some(method) = present {
            let private_reply =
                matches!(name, "commandDispatchWithEvents" | "playDispatchWithEvents");
            let callback = matches!(name, "commandDispatch" | "playDispatch");
            let native = matches!(name, "dispatch" | "dispatchCounts" | "dispatchGroups")
                || private_reply
                || (callback && !revisions);
            ensure!(
                method.access_flags.contains(Method::STATIC)
                    && (!(callback || matches!(name, "initialize" | "commandRegistration"))
                        || !method.access_flags.contains(Method::PRIVATE))
                    && (!private_reply || method.access_flags.contains(Method::PRIVATE))
                    && method.access_flags.contains(Method::NATIVE) == native
                    && method.descriptor.to_string() == descriptor,
                "wrong Java signature for {name}"
            );
        }
    }
    natives.check(&bridge, archive)
}

fn check_manifest(archive: &mut ZipArchive<fs::File>, expected: &[u8]) -> Result<()> {
    let mut actual = Vec::new();
    archive
        .by_name(manifest::PATH)
        .context("missing JAR manifest")?
        .take(expected.len() as u64 + 1)
        .read_to_end(&mut actual)?;
    ensure!(
        actual == expected,
        "JAR manifest disagrees with Cargo metadata"
    );
    Ok(())
}

// Called after metadata() has validated the Cargo declaration and matched
// fabric.mod.json. An author can own a generated name only for an absent trait.
fn check_authored_entrypoints(
    archive: &ZipArchive<fs::File>,
    m: &Mod,
    prefix: &str,
    settings: &Value,
) -> Result<()> {
    let mut authored = BTreeSet::new();
    if let Some(entries) = settings["java-entrypoints"].as_object() {
        for class in entries.values().filter_map(Value::as_array).flatten() {
            let name = class.as_str().context("invalid Java entrypoint")?;
            let path = format!("{}.class", name.replace('.', "/"));
            ensure!(
                archive.index_for_name(&path).is_some(),
                "missing Java entrypoint {name}"
            );
            authored.insert(path);
        }
    }
    for (i, (_, suffix, _, _)) in INITIALIZERS.iter().enumerate() {
        if m.flags & (1 << i) == 0 {
            let path = format!("{prefix}/{}{suffix}.class", m.class);
            ensure!(
                archive.index_for_name(&path).is_none() || authored.contains(&path),
                "unexpected Fabric initializer {path}"
            );
        }
    }
    Ok(())
}

// The verification JVM loads NativeBridge alone. Check the generated Fabric
// entrypoints without loading game classes or running user initialization.
fn check_initializers(
    archive: &mut ZipArchive<fs::File>,
    m: &Mod,
    prefix: &str,
    plan: &Plan,
) -> Result<()> {
    use cafebabe::{ClassAccessFlags as Class, MethodAccessFlags as Method};

    let mut bytes = Vec::new();
    let standard = INITIALIZERS
        .iter()
        .enumerate()
        .filter(|(i, _)| m.flags & (1 << i) != 0)
        .map(|(_, &(_, suffix, interface, callback))| {
            (
                format!("{prefix}/{}{suffix}", m.class),
                interface,
                callback,
                "()V",
            )
        });
    let datagen = plan.includes("content.datagen").then(|| {
        (
            format!("{prefix}/ServerPack"),
            "net.fabricmc.fabric.api.datagen.v1.DataGeneratorEntrypoint",
            "onInitializeDataGenerator",
            "(Lnet/fabricmc/fabric/api/datagen/v1/FabricDataGenerator;)V",
        )
    });
    for (name, interface, callback, signature) in standard.chain(datagen) {
        let path = format!("{name}.class");
        bytes.clear();
        archive
            .by_name(&path)
            .with_context(|| format!("missing Fabric initializer {name}"))?
            .read_to_end(&mut bytes)?;
        let class = cafebabe::parse_class_with_options(
            &bytes,
            ParseOptions::default().parse_bytecode(false),
        )
        .with_context(|| format!("invalid Fabric initializer {name}"))?;
        let expected = interface.replace('.', "/");
        ensure!(
            *class.this_class == name
                && class.access_flags.contains(Class::PUBLIC)
                && !class
                    .access_flags
                    .intersects(Class::INTERFACE | Class::ABSTRACT)
                && class
                    .interfaces
                    .iter()
                    .any(|implemented| **implemented == expected),
            "expected public Fabric initializer {name} implementing {interface}"
        );
        for (method, descriptor) in [("<init>", "()V"), (callback, signature)] {
            ensure!(
                class.methods.iter().any(|m| {
                    *m.name == *method
                        && m.access_flags.contains(Method::PUBLIC)
                        && !m
                            .access_flags
                            .intersects(Method::STATIC | Method::NATIVE | Method::ABSTRACT)
                        && m.descriptor.to_string() == descriptor
                }),
                "missing public Fabric initializer method {name}.{method}{descriptor}"
            );
        }
    }
    Ok(())
}

/// Verify the selected mod, native targets and declared Java adapters before launch.
fn inspect(project: &Project, jar: &Path) -> Result<String> {
    let mut archive = ZipArchive::new(fs::File::open(jar)?)?;
    archive.validate_header_consistency()?;
    jar::check_paths(&archive)?;
    let headers = manifest::encode(&project.package.metadata["fabric"], |path| {
        archive.index_for_name(path).is_some()
    })?;
    check_manifest(&mut archive, &headers)?;
    let info: Value = serde_json::from_reader(archive.by_name("fabric.mod.json")?)?;
    let mut platforms = BTreeSet::new();
    let mut natives = natives::Resources::default();
    let mut root = None;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        if natives::is_resource_directory(&mut entry)? {
            continue;
        }
        let entry_name = entry.name()?;
        ensure!(
            entry_name == manifest::PATH || !entry_name.eq_ignore_ascii_case(manifest::PATH),
            "duplicate JAR manifest {entry_name}"
        );
        let Some(name) = entry_name.strip_prefix("natives/") else {
            continue;
        };
        let (target, file) = name.split_once('/').context("invalid native path")?;
        ensure!(
            platforms.insert(target.to_owned()),
            "duplicate native for {target}"
        );
        let target = target.to_owned();
        let file = file.to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        let lib = Library::inspect(&target, bytes)?;
        ensure!(lib.filename() == file, "unexpected native filename {file}");
        natives.add(&lib)?;
        if let Some(previous) = &root {
            ensure!(
                *previous == lib.metadata,
                "platforms disagree on mod metadata"
            );
        } else {
            root = Some(lib.metadata);
        }
    }
    let m = root.context("no Rust Fabric native libraries")?;
    let plan = m.selection()?.plan()?;
    ensure!(!plan.probing(), "cannot load a discovery library");
    ensure!(
        info == metadata(&m, &project.package, &plan)?,
        "fabric.mod.json disagrees with the selected crate or native entrypoints"
    );
    ensure!(
        platforms.contains(&platform()),
        "missing host binary for {}",
        platform()
    );
    m.assets.check_overlays(
        archive
            .file_names_raw()
            .filter_map(|path| str::from_utf8(path).ok()),
    )?;
    m.assets.check_builtin_packs(
        archive
            .file_names_raw()
            .filter_map(|path| str::from_utf8(path).ok()),
    )?;
    m.assets.verify(|path| {
        let mut data = Vec::new();
        let max = crate::native::assets::MAX_FILE;
        archive
            .by_name(path)?
            .take((max + 1) as u64)
            .read_to_end(&mut data)?;
        ensure!(data.len() <= max, "oversized generated asset {path}");
        Ok(data)
    })?;
    let prefix = m.namespace.replace('.', "/");
    let mut class = Vec::new();
    archive
        .by_name(&format!("{prefix}/NativeBridge.class"))?
        .read_to_end(&mut class)?;
    check_native_resources(&class, &prefix, &natives, &plan, Some(&mut archive))?;
    let mut commands = Vec::new();
    let commands = match archive.by_name(&format!("{prefix}/ServerCommands.class")) {
        Ok(mut file) => {
            file.read_to_end(&mut commands)?;
            Some(commands.as_slice())
        }
        Err(zip::result::ZipError::FileNotFound) => None,
        Err(e) => return Err(e.into()),
    };
    commands::check(
        commands,
        &prefix,
        &plan,
        archive
            .index_for_name(&format!("{prefix}/ServerCommands$PlaySession.class"))
            .is_some(),
    )?;
    ensure!(
        archive
            .by_name(&format!("{prefix}/ServerCommands$TransferScope.class"))
            .is_ok()
            == plan.includes("server.transfers"),
        "unexpected or missing server transfer helper"
    );
    ensure!(
        archive
            .index_for_name(&format!("{prefix}/ClientPlay.class"))
            .is_some()
            == plan.includes("client.play"),
        "unexpected or missing client PLAY helper"
    );
    for name in ["PlayData", "PlayRoute"] {
        ensure!(
            archive
                .index_for_name(&format!("{prefix}/ServerCommands${name}.class"))
                .is_some()
                == plan.includes("server.play"),
            "unexpected or missing PLAY helper {name}"
        );
    }
    client::inspect(&mut archive, &m, &prefix, &plan)?;
    content::inspect(&mut archive, &prefix, &plan)?;
    sections::inspect(&mut archive, &prefix, &plan)?;
    filter_validation::inspect(&mut archive, &prefix, &plan)?;
    nested::inspect(&project.package, &m.id, &mut archive)?;
    hooks::inspect(&mut archive, &m, &plan, &class)?;
    for (side, expected) in [
        ("ClientAdapters", plan.events.iter().any(|e| e.client)),
        ("ServerAdapters", plan.events.iter().any(|e| !e.client)),
        ("ItemTable", plan.includes("table.items")),
        ("Snapshots", plan.snapshots()),
        ("Interactions", plan.includes("type.InteractionResult")),
    ] {
        let name = format!("{prefix}/NativeBridge${side}.class");
        ensure!(
            archive.by_name(&name).is_ok() == expected,
            "unexpected or missing helper {name}"
        );
    }
    check_authored_entrypoints(&archive, &m, &prefix, &project.package.metadata["fabric"])?;
    datagen::inspect(&m, &plan, &mut archive, &prefix)?;
    check_initializers(&mut archive, &m, &prefix, &plan)?;
    Ok(m.namespace)
}

/// An inspected JAR owned until the last requested game process exits.
pub struct VerifiedJar {
    directory: tempfile::TempDir,
    path: PathBuf,
}

impl VerifiedJar {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn close(self) -> Result<()> {
        self.directory.close().context("removing verified JAR")
    }
}

// A publisher can replace a JAR between inspection and JVM startup. Copy
// from one open handle before inspection, including for external read-only
// archives. Do not hard-link a mutable input or hold locks across user code.
fn snapshot_jar(root: &Path, jar: &Path) -> Result<(tempfile::TempDir, PathBuf)> {
    ensure!(jar.metadata()?.is_file(), "expected a regular JAR");
    let source = fs::File::open(jar)?;
    let size = source.metadata()?.len();
    let mut builder = tempfile::Builder::new();
    builder.prefix("verify-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let directory = builder.tempdir_in(root)?;
    let path = directory
        .path()
        .join(jar.file_name().context("missing JAR name")?);
    let mut output = fs::File::create_new(&path)?;
    let copied = std::io::copy(&mut source.take(size.saturating_add(1)), &mut output)?;
    ensure!(copied == size, "JAR size changed during snapshot");
    Ok((directory, path))
}

/// In a separate JVM, prove that the host's native binary and the Java ABI agree.
pub fn verify(tools: &Tools, project: &Project, jar: &Path) -> Result<VerifiedJar> {
    fs::create_dir_all(&project.target)?;
    let (directory, path) = snapshot_jar(&project.target, jar)?;
    verify_in_scratch(tools, project, &path)?
        .close()
        .context("removing verification scratch")?;
    Ok(VerifiedJar { directory, path })
}

// Keep extraction beside the disposable verifier until its JVM exits. A
// verification never needs native libraries from earlier builds. The loader
// still uses its normal persistent cache when the mod runs in Minecraft.
fn verify_in_scratch(tools: &Tools, project: &Project, jar: &Path) -> Result<tempfile::TempDir> {
    let namespace = inspect(project, jar)?;
    relocated::verify(tools, &project.package.metadata["fabric"], jar)?;
    let temp = tempdir_in(&project.target)?;
    let verify = temp.path().join("Verify.java");
    fs::write(&verify, include_str!("../templates/Verify.java"))?;
    run(tools
        .java("java")?
        .arg("--enable-native-access=ALL-UNNAMED")
        .arg(format!(
            "-Drustfabric.cache={}",
            temp.path().join("natives").display()
        ))
        .arg("-cp")
        .arg(env::join_paths([jar])?)
        .arg(verify)
        .arg(format!("{namespace}.NativeBridge")))?;
    Ok(temp)
}
