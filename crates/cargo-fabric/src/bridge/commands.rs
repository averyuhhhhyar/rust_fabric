//! Generate and verify the selected Brigadier adapter and block batch methods.
use super::{Mod, Plan, hooks, selected};
use anyhow::{Result, ensure};
use cafebabe::ParseOptions;
use std::{path::Path, process::Command};

pub(super) fn compile(m: &Mod, plan: &Plan, tmp: &Path, javac: &mut Command) -> Result<()> {
    if plan.includes("client.play") {
        hooks::source(
            tmp,
            &format!("{}.ClientPlay", m.namespace),
            include_str!("../../../../java/bridge/ClientPlay.java.in"),
            javac,
        )?;
    }
    if plan.includes("server.context") {
        let feedback = selected(
            include_str!("../../../../java/bridge/ServerFeedback.java.in"),
            |key| match key {
                "no_held_gate" => !plan.held_interactions(),
                _ => plan.includes(key),
            },
        );
        let blocks = block_methods(plan);
        let read_entities = plan.includes("server.block_entities")
            || plan.includes("server.snapshot_points_with_entities");
        let entities = if read_entities || plan.includes("server.destroy_blocks") {
            selected(
                include_str!("../../../../java/bridge/ServerBlockEntities.java.in"),
                |key| {
                    if key == "read_entities" {
                        read_entities
                    } else {
                        plan.includes(key)
                    }
                },
            )
        } else {
            String::new()
        };
        hooks::source(
            tmp,
            &format!("{}.ServerCommands", m.namespace),
            &context_source(plan)
                .replace("@FEEDBACK@", &feedback)
                .replace("@BLOCKS@", &blocks)
                .replace("@BIOMES@", &biome_methods(plan))
                .replace("@BLOCK_ENTITIES@", &entities),
            javac,
        )?;
    }
    Ok(())
}

fn context_source(plan: &Plan) -> String {
    let source = selected(
        include_str!("../../../../java/bridge/ServerCommands.java.in"),
        |key| match key {
            "command_observer" => plan.command_registration().is_some(),
            "commands_only" => plan.command_registration().is_none(),
            _ => plan.includes(key),
        },
    );
    if !plan.includes("server.play") {
        return source;
    }
    source
        .replace(
            "@PLAY@",
            &selected(
                include_str!("../../../../java/bridge/ServerPlay.java.in"),
                |key| plan.includes(key),
            ),
        )
        .replace(
            "@PLAY_SESSIONS@",
            include_str!("../../../../java/bridge/ServerPlaySessions.java.in"),
        )
}

fn biome_methods(plan: &Plan) -> String {
    selected(
        include_str!("../../../../java/bridge/ServerBiomes.java.in"),
        |key| plan.includes(key),
    )
}

fn block_methods(plan: &Plan) -> String {
    if !plan.includes("server.level") {
        return String::new();
    }
    // Sparse entity reads and destruction return ordinary Java arrays.
    // Only operations writing directly into a Rust buffer need outputInts.
    let both_directions = plan.includes("server.snapshot_points_into")
        || plan.includes("server.apply_into")
        || plan.includes("server.apply_biomes");
    selected(
        include_str!("../../../../java/bridge/ServerBlocks.java.in"),
        |key| match key {
            "volume" => {
                plan.includes("server.snapshot")
                    || plan.includes("server.snapshot_into")
                    || plan.includes("server.snapshot_biomes")
            }
            "read" => plan.includes("server.snapshot") || plan.includes("server.snapshot_into"),
            "write" => plan.includes("server.apply") || plan.includes("server.apply_into"),
            "update_writes" => {
                plan.includes("server.block_updates")
                    && (plan.includes("server.apply")
                        || plan.includes("server.apply_into")
                        || plan.includes("server.block_entities"))
            }
            "server.block_updates" => plan.includes(key),
            "input" => {
                both_directions
                    || plan.includes("server.destroy_blocks")
                    || plan.includes("server.snapshot_points_with_entities")
            }
            "output" => {
                both_directions
                    || plan.includes("server.snapshot_into")
                    || plan.includes("server.snapshot_biomes")
            }
            "server.transfer_bytes"
            | "server.block_properties"
            | "server.blocks"
            | "server.transfers"
            | "server.snapshot"
            | "server.apply"
            | "server.snapshot_into"
            | "server.snapshot_points_into"
            | "server.apply_into" => plan.includes(key),
            _ => panic!("unknown Java block helper {key}"),
        },
    )
}

pub(super) fn check(
    class: Option<&[u8]>,
    prefix: &str,
    plan: &Plan,
    has_play_session: bool,
) -> Result<()> {
    use cafebabe::MethodAccessFlags as Method;
    ensure!(
        class.is_some() == plan.includes("server.context"),
        "unexpected or missing ServerCommands class"
    );
    ensure!(
        !has_play_session || plan.includes("server.play"),
        "unexpected PLAY session helper"
    );
    let Some(bytes) = class else {
        return Ok(());
    };
    let adapter =
        cafebabe::parse_class_with_options(bytes, ParseOptions::default().parse_bytecode(false))?;
    ensure!(
        *adapter.this_class == format!("{prefix}/ServerCommands"),
        "wrong server command class"
    );
    if plan.includes("server.play") {
        // Earlier JARs with the same wire version keep sessions in a map
        // without a helper. Require the nested class only for the new field.
        let session = format!("L{prefix}/ServerCommands$PlaySession;");
        ensure!(
            adapter
                .fields
                .iter()
                .any(|field| field.descriptor.to_string() == session)
                == has_play_session,
            "unexpected or missing PLAY session helper"
        );
    }
    let blocks = plan.includes("server.blocks");
    let entities = plan.includes("server.block_entities");
    for (name, descriptor, enabled) in [
        ("install", "()V", plan.includes("server.commands")),
        (
            "observeRegistration",
            "()V",
            plan.command_registration().is_some(),
        ),
        (
            "registerPlayCodecs",
            "(ILjava/lang/String;II)V",
            plan.includes("client.play"),
        ),
        (
            "registerPlay",
            "(ILjava/lang/String;II)V",
            plan.includes("server.play"),
        ),
        ("playConnection", "()J", plan.includes("server.play")),
        ("sendPlay", "(IJ[BZ)Z", plan.includes("server.play")),
        (
            "permitted",
            "(Ljava/lang/String;)Z",
            plan.includes("server.permissions"),
        ),
        ("replyStyled", "(Ljava/lang/String;[I)V", true),
        (
            "levels",
            "()[Ljava/lang/String;",
            plan.includes("server.levels"),
        ),
        (
            "commandLevel",
            "()Lnet/minecraft/server/level/ServerLevel;",
            plan.includes("server.level_java"),
        ),
        (
            "commandSource",
            "()Lnet/minecraft/commands/CommandSourceStack;",
            plan.includes("server.source_java"),
        ),
        (
            "commandInput",
            "()Ljava/lang/String;",
            plan.includes("server.command_java"),
        ),
        (
            "withBlockUpdates",
            "(I)Ljava/lang/Object;",
            plan.includes("server.block_updates"),
        ),
        (
            "withLevel",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            plan.includes("server.with_level"),
        ),
        (
            "replyRich",
            "(Ljava/lang/String;[I)V",
            plan.includes("server.chat"),
        ),
        (
            "playerName",
            "()Ljava/lang/String;",
            plan.includes("server.player_name"),
        ),
        (
            "onlinePlayerId",
            "(Ljava/lang/String;)Ljava/lang/String;",
            plan.includes("server.online_player"),
        ),
        (
            "publishItems",
            "(ILjava/lang/String;)Z",
            plan.includes("server.held_filters"),
        ),
        ("forgetItems", "(IZ)V", plan.includes("server.held_filters")),
        (
            "heldItem",
            "(Z)Ljava/lang/String;",
            plan.includes("server.held_item"),
        ),
        (
            "heldName",
            "(Z)Ljava/lang/String;",
            plan.includes("server.held_name"),
        ),
        (
            "itemName",
            "(Ljava/lang/String;)Ljava/lang/String;",
            plan.includes("server.item_name"),
        ),
        ("setFlying", "(Z)Z", plan.includes("server.flight")),
        ("gameTime", "()J", plan.includes("server.game_time")),
        (
            "giveItem",
            "(Ljava/lang/String;I)I",
            plan.includes("server.give_item"),
        ),
        (
            "configDir",
            "()Ljava/lang/String;",
            plan.includes("server.config_dir"),
        ),
        ("teleportPlayer", "(DDD)Z", true),
        ("snapshot", "(IIIIII)[I", plan.includes("server.snapshot")),
        (
            "snapshotInto",
            "(IIIIIIJI)V",
            plan.includes("server.snapshot_into"),
        ),
        ("stateTraits", "(I)I", blocks),
        ("apply", "([I)[I", plan.includes("server.apply")),
        ("applyInto", "(JIJI)V", plan.includes("server.apply_into")),
        ("blockState", "(Ljava/lang/String;)I", blocks),
        ("blockName", "(I)Ljava/lang/String;", blocks),
        (
            "biomeKeys",
            "()Ljava/lang/String;",
            plan.includes("server.biomes"),
        ),
        (
            "snapshotBiomes",
            "(IIIIIIJI)Ljava/lang/String;",
            plan.includes("server.snapshot_biomes"),
        ),
        (
            "applyBiomes",
            "(Ljava/lang/String;JIJI)Ljava/lang/String;",
            plan.includes("server.apply_biomes"),
        ),
        (
            "blockProperties",
            "(Ljava/lang/String;)Ljava/lang/String;",
            plan.includes("server.block_properties"),
        ),
        (
            "snapshotPointsInto",
            "(JIJI)V",
            plan.includes("server.snapshot_points_into"),
        ),
        ("snapshotWithEntities", "(IIIIII)[I", entities),
        ("applyWithEntities", "([I[BI)[I", entities),
        (
            "snapshotPointsWithEntities",
            "(JI)[I",
            plan.includes("server.snapshot_points_with_entities"),
        ),
        (
            "destroyBlocks",
            "(JIZI)[I",
            plan.includes("server.destroy_blocks"),
        ),
        (
            "takeEntities",
            "()[B",
            entities
                || plan.includes("server.snapshot_points_with_entities")
                || plan.includes("server.destroy_blocks"),
        ),
    ] {
        let mut matching = adapter.methods.iter().filter(|m| *m.name == *name);
        let method = matching.next();
        ensure!(
            method.is_some() == enabled && matching.next().is_none(),
            "unexpected or missing server method {name}"
        );
        if let Some(method) = method {
            ensure!(
                method.descriptor.to_string() == descriptor
                    && method.access_flags.contains(Method::STATIC)
                        == matches!(
                            name,
                            "install"
                                | "registerPlay"
                                | "registerPlayCodecs"
                                | "observeRegistration"
                        )
                    && (name != "observeRegistration"
                        || !method.access_flags.contains(Method::PRIVATE))
                    && !method.access_flags.contains(Method::NATIVE),
                "wrong server command signature for {name}"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fabric_codegen::usage::{Mode, Selection};

    #[test]
    fn original_command_input_requires_an_explicit_observer() -> Result<()> {
        for (keys, expected) in [
            (vec!["server.commands", "server.source_java"], false),
            (vec!["server.command_java"], true),
        ] {
            let plan = Selection::new(
                Mode::Selected,
                keys.into_iter().map(str::to_owned).collect(),
            )
            .plan()?;
            let source = context_source(&plan);
            assert!(source.contains("commandSource()"));
            assert_eq!(source.contains("String commandInput()"), expected);
            assert_eq!(
                source.matches("context.originalInput = input;").count(),
                usize::from(expected)
            );
            if expected {
                let guard = source.find("!permission.test(stack)").unwrap();
                let capture = source.find("context.originalInput = input;").unwrap();
                let invoke = source.find("commandDispatch(context, direct").unwrap();
                assert!(guard < capture && capture < invoke);
            }
        }
        Ok(())
    }

    #[test]
    fn dispatchers_have_one_registration_for_each_active_side() -> Result<()> {
        let event = "event.CommandRegistrationCallback.EVENT";
        let client_event = "event.ClientCommandRegistrationCallback.EVENT";
        for (keys, combined) in [
            (vec![event], false),
            (vec!["server.commands"], false),
            (vec!["server.commands", client_event], false),
            (vec![event, "server.commands"], true),
            (
                vec![
                    event,
                    "server.commands",
                    client_event,
                    "event.ClientReceiveMessageEvents.ALLOW_CHAT",
                ],
                true,
            ),
        ] {
            let plan = Selection::new(
                Mode::Selected,
                keys.iter().copied().map(str::to_owned).collect(),
            )
            .plan()?;
            let source = context_source(&plan);
            let adapters = super::super::adapters(&plan);
            let command = "CommandRegistrationCallback.EVENT.register(";
            assert_eq!(
                source.matches(command).count(),
                usize::from(keys.contains(&"server.commands"))
            );
            assert_eq!(
                adapters
                    .matches("v2.CommandRegistrationCallback.EVENT.register(")
                    .count(),
                usize::from(!combined && keys.contains(&event))
            );
            assert_eq!(
                adapters
                    .matches("ClientCommandRegistrationCallback.EVENT.register(")
                    .count(),
                usize::from(keys.contains(&client_event))
            );
            assert_eq!(
                source.contains("NativeBridge.commandRegistration("),
                combined
            );
            assert_eq!(
                adapters.contains("ServerCommands.observeRegistration()"),
                combined
            );
            assert_eq!(
                adapters.contains("static void commandRegistration("),
                combined
            );
            if let Some(registration) = plan.command_registration() {
                let padding = ", null".repeat(plan.layout.objects - 3);
                assert!(adapters.contains(&format!(
                    "fire({}, dispatcher, context, catalog{padding}, selection",
                    registration.id
                )));
                assert!(source.contains("if (observingCommands)"));
            }
        }
        Ok(())
    }

    #[test]
    fn suggestions_check_the_server_before_live_player_access() -> Result<()> {
        let plan = Selection::new(Mode::Selected, ["server.commands".to_owned()].into()).plan()?;
        let java = context_source(&plan);
        let (_, suggest) = java.split_once("SuggestionProviders.serverOnly(").unwrap();
        let owner = suggest.find("!server.isSameThread()").unwrap();
        let player = suggest.find("command.getSource().entity()").unwrap();
        let stack = suggest.find("player.createCommandSourceStack()").unwrap();
        let same = suggest.find("stack.getServer() != server").unwrap();
        let dispatch = suggest.find("NativeBridge.commandDispatch(").unwrap();
        assert!(owner < player && player < stack && stack < same && same < dispatch);
        Ok(())
    }

    #[test]
    fn play_codec_and_receiver_are_selected_together() -> Result<()> {
        for key in ["server.play", "server.commands", "server.player_context"] {
            let plan = Selection::new(Mode::Selected, [key.to_owned()].into()).plan()?;
            let code = context_source(&plan);
            for marker in [
                "ServerPlayNetworking",
                "NativeBridge.playDispatch",
                "class PlaySession",
                "playConnection()",
                "sendPlay(",
            ] {
                assert_eq!(code.contains(marker), key == "server.play");
            }
            assert!(!code.contains("@PLAY@") && !code.contains("@PLAY_SESSIONS@"));
        }
        Ok(())
    }

    fn selected_blocks(key: &str) -> Result<String> {
        let plan = Selection::new(Mode::Selected, [key.to_owned()].into()).plan()?;
        Ok(block_methods(&plan))
    }

    #[test]
    fn actor_only_events_omit_brigadier_and_native_command_dispatch() -> Result<()> {
        for (keys, commands, permissions) in [
            (vec!["server.player_context"], false, false),
            (
                vec!["server.player_context", "server.permissions"],
                false,
                true,
            ),
            (vec!["server.commands"], true, true),
        ] {
            let plan = Selection::new(Mode::Selected, keys.into_iter().map(String::from).collect())
                .plan()?;
            let source = context_source(&plan);
            assert_eq!(source.contains("static void install("), commands);
            assert_eq!(source.contains("CommandRegistrationCallback"), commands);
            assert_eq!(source.contains("NativeBridge.commandDispatch"), commands);
            assert_eq!(source.contains("PermissionPredicates"), permissions);
            assert_eq!(source.contains("boolean permitted("), permissions);
        }
        Ok(())
    }

    #[test]
    fn update_scope_does_not_enable_writers() -> Result<()> {
        for key in [
            "server.apply",
            "server.apply_into",
            "server.block_entities",
            "server.destroy_blocks",
            "server.snapshot_points_with_entities",
            "server.snapshot",
            "server.with_level",
        ] {
            for enabled in [false, true] {
                let mut calls = vec![key.to_owned()];
                if enabled {
                    calls.push("server.block_updates".to_owned());
                }
                let plan = Selection::new(Mode::Selected, calls.into_iter().collect()).plan()?;
                let writes = matches!(
                    key,
                    "server.apply" | "server.apply_into" | "server.block_entities"
                );
                assert_eq!(context_source(&plan).contains("withBlockUpdates("), enabled);
                let helpers = block_methods(&plan);
                assert_eq!(helpers.contains("finishWrite("), enabled && writes);
                assert_eq!(
                    helpers.contains("writeRecords("),
                    matches!(key, "server.apply" | "server.apply_into")
                );
                assert_eq!(
                    helpers.contains("updateFromNeighbourShapes("),
                    enabled && matches!(key, "server.apply" | "server.apply_into")
                );
            }
        }
        Ok(())
    }

    #[test]
    fn biome_adapters_only_include_selected_operations() -> Result<()> {
        for key in [
            "server.blocks",
            "server.biomes",
            "server.snapshot_biomes",
            "server.apply_biomes",
        ] {
            let plan = Selection::new(Mode::Selected, [key.to_owned()].into()).plan()?;
            let code = biome_methods(&plan);
            let helpers = block_methods(&plan);
            assert_eq!(code.contains("biomeKeys("), key == "server.biomes");
            assert_eq!(
                code.contains("snapshotBiomes("),
                key == "server.snapshot_biomes"
            );
            assert_eq!(code.contains("applyBiomes("), key == "server.apply_biomes");
            assert_eq!(helpers.contains("inputInts("), key == "server.apply_biomes");
            assert_eq!(
                helpers.contains("outputInts("),
                matches!(key, "server.snapshot_biomes" | "server.apply_biomes")
            );
            assert_eq!(helpers.contains("volume("), key == "server.snapshot_biomes");
            assert_eq!(helpers.contains("blockState("), key == "server.blocks");
            assert!(helpers.contains("ServerLevel level("));
            assert!(!helpers.contains("readVolume("));
        }
        Ok(())
    }

    /// Distinct Java packages let one javac invocation check fully
    /// isolated selections. No class may borrow a sibling's SectionRead,
    /// transfer direction, block metadata or Brigadier implementation.
    #[test]
    #[ignore = "compiles each selected server adapter with the managed JDK"]
    fn checked_usage_standalone_server_transfers() -> Result<()> {
        use crate::{
            bridge::sections,
            tools::{Tools, run, versions},
        };
        use std::{env, fs};

        let tools = Tools::new(false)?;
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut javac = tools.java("javac")?;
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
            .arg(root);
        let mut emitted = Vec::new();
        let mut classpath = None;
        for (index, key) in [
            "server.level_java",
            "server.source_java",
            "server.block_updates",
            "server.snapshot_into",
            "server.apply_into",
            "server.snapshot_points_into",
            "server.snapshot_points_with_entities",
            "server.destroy_blocks",
            "server.transfer_bytes",
            "server.biomes",
            "server.snapshot_biomes",
            "server.apply_biomes",
        ]
        .into_iter()
        .enumerate()
        {
            let plan = Selection::new(Mode::Selected, [key.to_owned()].into()).plan()?;
            assert_eq!(
                plan.includes("server.level"),
                !matches!(key, "server.level_java" | "server.source_java")
            );
            assert!(!plan.includes("server.blocks"));
            assert!(!plan.includes("server.commands"));
            let cp = tools.bridge_classpath(&plan, false)?;
            if let Some(existing) = &classpath {
                assert_eq!(existing, &cp, "different classpath for {key}");
            } else {
                javac.arg("-classpath").arg(env::join_paths(&cp)?);
                classpath = Some(cp);
            }
            let namespace = format!("dev.rustfabric.standalone.case{index}");
            let module: Mod = serde_json::from_value(serde_json::json!({
                "namespace":namespace,"package":"standalone-server",
                "id":"standalone_server","class":"StandaloneServer","symbol":"standalone_server_initialize"
            }))?;
            compile(&module, &plan, root, &mut javac)?;
            sections::compile(&module, &plan, root, &mut javac)?;
            emitted.push((namespace.replace('.', "/"), key, plan));
        }

        run(&mut javac)?;
        for (prefix, key, plan) in emitted {
            let classes = root.join(&prefix);
            let adapter = fs::read(classes.join("ServerCommands.class"))?;
            check(
                Some(&adapter),
                &prefix,
                &plan,
                classes.join("ServerCommands$PlaySession.class").exists(),
            )?;
            assert_eq!(
                classes.join("SectionRead.class").exists(),
                key == "server.snapshot_into"
            );
            assert_eq!(
                classes.join("ServerCommands$TransferScope.class").exists(),
                !matches!(
                    key,
                    "server.biomes"
                        | "server.level_java"
                        | "server.source_java"
                        | "server.block_updates"
                )
            );
            let entities = matches!(
                key,
                "server.snapshot_points_with_entities" | "server.destroy_blocks"
            );
            for name in ["CapturedEntities", "CapturedEntities$Frames"] {
                let class = format!("ServerCommands${name}.class");
                assert_eq!(classes.join(&class).exists(), entities, "{key}: {class}");
            }
            eprintln!("verified isolated Java adapter: {key}");
        }
        Ok(())
    }

    #[test]
    fn server_transfers_keep_only_the_selected_abi_and_direction() -> Result<()> {
        let metadata = selected_blocks("server.blocks")?;
        assert!(!metadata.contains("TransferScope"));
        assert!(!metadata.contains("blockProperties("));
        let properties = selected_blocks("server.block_properties")?;
        assert!(properties.contains("blockProperties("));
        assert!(!properties.contains("TransferScope"));
        assert!(!metadata.contains("readVolume"));
        assert!(!metadata.contains("writeRecords"));

        let read = selected_blocks("server.snapshot_into")?;
        assert!(read.contains("snapshotInto("));
        assert!(read.contains("TransferScope"));
        assert!(!read.contains("inputInts"));
        assert!(!read.contains("outputBytes"));
        assert!(!read.contains("int[] snapshot("));
        assert!(!read.contains("writeRecords"));

        let write = selected_blocks("server.apply_into")?;
        assert!(write.contains("applyInto("));
        assert!(write.contains(".asReadOnly()"));
        assert!(!write.contains("int[] apply("));
        assert!(!write.contains("readVolume"));
        let sparse = selected_blocks("server.snapshot_points_into")?;
        assert!(sparse.contains("snapshotPointsInto("));
        assert!(sparse.contains("inputInts"));
        assert!(sparse.contains("outputInts"));
        for excluded in ["inputBytes", "readVolume", "writeRecords", "snapshotInto("] {
            assert!(!sparse.contains(excluded));
        }
        for key in [
            "server.destroy_blocks",
            "server.snapshot_points_with_entities",
        ] {
            let input = selected_blocks(key)?;
            assert!(input.contains("inputInts("), "{key}");
            assert!(!input.contains("outputInts("), "{key}");
        }
        let nbt = selected_blocks("server.transfer_bytes")?;
        assert!(!nbt.contains("inputInts("));
        assert!(!nbt.contains("outputInts("));
        assert!(nbt.contains("inputBytes"));
        assert!(nbt.contains("outputBytes"));
        assert!(!nbt.contains("writeRecords"));

        for name in ["server.snapshot", "server.apply"] {
            let arrays = selected_blocks(name)?;
            assert!(arrays.contains("MemorySegment.ofArray"));
            assert!(!arrays.contains("TransferScope"));
            assert!(!arrays.contains("reinterpret"));
        }
        Ok(())
    }
}
