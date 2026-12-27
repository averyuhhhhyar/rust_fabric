use fabric::{
    ModInitializer, Result,
    java::{JByteArray, JObject, Java},
    server::commands::{self, Command, Context, Permission, Span},
};

#[fabric::init(id = "rust-fabric-commands")]
pub struct CommandFixture;

fn observe_registration() {
    use fabric::event::CommandRegistrationCallback;
    use fabric::minecraft::CommandSelection;
    use std::cell::Cell;
    use std::sync::Once;

    thread_local! {
        static PENDING: Cell<Option<CommandSelection>> = const { Cell::new(None) };
        static SEEN: Cell<i32> = const { Cell::new(0) };
    }
    CommandRegistrationCallback::EVENT.register(|dispatcher, _, selection| {
        dispatcher.with_java(|_, _| Ok(()))?;
        assert!(PENDING.replace(Some(selection)).is_none());
        Ok(())
    });
    CommandRegistrationCallback::EVENT.register_local(|_, context, selection| {
        assert_eq!(PENDING.take(), Some(selection));
        // Adding this literal during the initial callback must make it
        // immediately visible, including in the first server dispatcher.
        static ADD: Once = Once::new();
        ADD.call_once(|| {
            commands::register(
                Command::new("/rf_observed", |_, _, _| Ok(SEEN.replace(0))).public(),
            )
            .unwrap();
        });
        let kind = match selection {
            CommandSelection::All => 1,
            CommandSelection::Dedicated => 2,
            CommandSelection::Integrated => 3,
            CommandSelection::Unknown(_) => return Err(fabric::FabricError::WrongObjectType),
        };
        let features = if context.enabled_features()?.is_empty()? {
            0
        } else {
            4
        };
        SEEN.set(SEEN.get().wrapping_shl(3) | kind | features);
        Ok(())
    });
}

impl ModInitializer for CommandFixture {
    fn on_initialize() {
        observe_registration();
        use fabric::minecraft::{Direction, InteractionResult};
        fabric::event::UseBlockCallback::EVENT.register(|player, _, _, hit| {
            let face = hit.direction()?;
            let result = commands::with_player(player, |context| {
                // A sibling view shares the borrowed environment. A nested
                // getter fails before JNI and leaves the context usable.
                assert!(matches!(hit.direction(), Err(fabric::FabricError::TryLock)));
                assert_eq!(face, Direction::East);
                assert_eq!(context.player_name()?.as_deref(), Some("test-mock-player"));
                Ok(InteractionResult::Consume)
            })?;
            assert_eq!(hit.direction()?, face);
            Ok(result.unwrap_or(InteractionResult::Pass))
        });
        fabric::event::AttackBlockCallback::EVENT.register(|player, _, _, _, _| {
            let result = commands::with_player(player, |context| {
                use fabric::server::player::Hand;
                assert!(!context.redirected());
                assert_eq!(context.player_name()?.as_deref(), Some("test-mock-player"));
                assert!(context.player_id()?.is_some());
                assert!(context.with_source_java(is_player)?);
                assert_eq!(
                    context.held_item(Hand::Main)?.as_deref(),
                    Some("minecraft:wooden_axe")
                );
                assert_eq!(
                    context.held_name(Hand::Main)?.as_deref(),
                    Some("Wooden Axe")
                );
                assert!(context.held_name(Hand::Off)?.is_none());
                assert_eq!(context.give_item("stick", 1)?, 1);
                Ok(InteractionResult::Success)
            })?;
            Ok(result.unwrap_or(InteractionResult::Pass))
        });
        commands::register(
            Command::new("/rf_late", |_, _, input| match input {
                "success" => {
                    fabric::event::UseItemCallback::EVENT
                        .server_side()
                        .main_hand()
                        .register_local(|_, _, _| Ok(InteractionResult::SuccessServer));
                    Ok(i32::MIN)
                }
                "fail" => {
                    fabric::event::AttackEntityCallback::EVENT
                        .register_local(|_, _, _, _, _| Ok(InteractionResult::Fail));
                    Err(fabric::FabricError::WrongObjectType)
                }
                "maximum" => Ok(i32::MAX),
                _ => Ok(0),
            })
            .public(),
        )
        .unwrap();
        commands::register(Command::new("/rf_bulk", bulk).permission("rustfabric:commands.bulk"))
            .unwrap();
        commands::register(
            Command::new("/rf_files", |_, _, _| Ok(1))
                .aliases(&["/rf_paths"])
                .public()
                .complete(|_, literal, raw| {
                    if matches!(raw, "😀 keep #air" | "😀 omit #air") {
                        assert_eq!(literal, "/rf_paths");
                        let words = vec!["#air".to_owned(), "#air_only".to_owned()];
                        let choices = fabric::server::brigadier::Suggestions::word(raw, words);
                        return Ok(if raw == "😀 keep #air" {
                            choices.including_unchanged()
                        } else {
                            choices
                        });
                    }
                    fabric::event::UseEntityCallback::EVENT
                        .register_local(|_, _, _, _, _| Ok(InteractionResult::Success));
                    assert_eq!(literal, "/rf_paths");
                    assert_eq!(raw, "😀 β \"two wo");
                    Ok(fabric::server::brigadier::Suggestions::word(
                        raw,
                        vec!["\"two words.schem\"".into()],
                    ))
                }),
        )
        .unwrap();
        const NODES: &[&str] = &["rustfabric:commands.test", "rustfabric:commands.group"];
        commands::register(
            Command::new("/rf_alias", |context, name, args| {
                assert_eq!(name, "/rf_short");
                assert_eq!(args, "β");
                assert!(!context.redirected());
                observe_alias(context)
            })
            .aliases(&["/rf_short"])
            .requires(Permission::AnyOf(NODES)),
        )
        .unwrap();
        commands::register(
            Command::new("/rf_all", |_, _, _| Ok(15)).requires(Permission::AllOf(NODES)),
        )
        .unwrap();
    }
}

#[fabric::java_method(
    class = "net.minecraft.server.level.ServerLevel",
    name = "getMinY",
    kind = "virtual"
)]
fn minimum_y(java: &mut Java, level: &JObject<'_>) -> Result<i32> {}

#[fabric::java_method(class = "java.util.Arrays", name = "copyOf", descriptor = "([BI)[B")]
fn copy_bytes<'a>(
    java: &mut Java<'_, 'a>,
    array: &JObject<'a>,
    length: i32,
) -> Result<JObject<'a>> {
}

#[fabric::java_method(class = "java.lang.Math", name = "abs")]
fn absolute(java: &mut Java, value: i32) -> Result<i32> {}

#[fabric::java_method(class = "java.lang.Integer", name = "parseInt")]
fn parse_int(java: &mut Java, value: &str) -> Result<i32> {}

#[fabric::java_method(
    class = "net.minecraft.commands.CommandSourceStack",
    name = "isPlayer",
    kind = "virtual"
)]
fn is_player(java: &mut Java, stack: &JObject<'_>) -> Result<bool> {}

fn observe_alias(context: &mut Context) -> Result<i32> {
    use fabric::{FabricError::WrongObjectType, java::JString};

    fn input<'a>(
        java: &mut Java<'_, 'a>,
        actor: &JObject<'a>,
        text: &JString<'a>,
    ) -> Result<JObject<'a>> {
        assert!(!is_player(java, actor)?);
        Ok(java.env.new_local_ref(text)?.into())
    }

    let failed = context.with_command_java(
        |_, _, _| Err(WrongObjectType),
        |_, _| -> Result<()> { panic!("ran after begin failed") },
        |_, _, _| panic!("finished after begin failed"),
    );
    assert!(matches!(failed, Err(WrongObjectType)));
    let failed = context.with_command_java(
        input,
        |_, _| Err::<(), _>(WrongObjectType),
        |_, _, _| panic!("finished after execution failed"),
    );
    assert!(matches!(failed, Err(WrongObjectType)));
    let failed = context.with_command_java(input, |_, _| Ok(()), |_, _, _| Err(WrongObjectType));
    assert!(matches!(failed, Err(WrongObjectType)));

    let mut seen = None;
    let output = context.with_command_java(
        input,
        |nested, observing| {
            assert!(observing);
            nested.with_command_java(
                |_, _, _| Ok(JObject::null()),
                |inner, watching| {
                    assert!(!watching && !inner.redirected());
                    assert!(!inner.with_source_java(is_player)?);
                    Ok(14)
                },
                |_, _, _| panic!("unexpected null-token callback"),
            )
        },
        |java, token, result| {
            assert_eq!(*result, 14);
            let local = java.env.new_local_ref(token)?;
            let text = java
                .env
                .cast_local::<JString>(local)?
                .try_to_string(java.env)?;
            seen = Some(text);
            Ok(())
        },
    )?;
    match seen.as_deref() {
        Some("/rf_short β") => Ok(output),
        Some("//rf_short β") => Ok(output + 2),
        _ => Err(WrongObjectType),
    }
}

fn bulk(source: &mut Context<'_, '_>, name: &str, args: &str) -> Result<i32> {
    assert_eq!(name, "/rf_bulk");
    assert_eq!(source.redirected(), matches!(args, "" | "  space  β"));
    if source.redirected() {
        source.with_command_java(
            |java, _, input| {
                let expected = if args.is_empty() {
                    "execute positioned ~ ~ ~ run /rf_bulk"
                } else {
                    "execute positioned ~ ~ ~ run /rf_bulk   space  β"
                };
                assert_eq!(input.try_to_string(java.env)?, expected);
                Ok(JObject::null())
            },
            |nested, watching| {
                assert!(!watching && nested.redirected());
                Ok(())
            },
            |_, _, _| unreachable!(),
        )?;
    }
    if let Some(value) = args.strip_prefix("level ") {
        let original = source.dimension()?;
        let other = source
            .levels()?
            .into_iter()
            .find(|other| other.dimension != original && other.dimension == "minecraft:the_nether")
            .expect("missing Nether");
        let bytes = source.with_java(|java| {
            let original = java.env.byte_array_from_slice(&[0, 1, 127, 128, 255])?;
            let copy = copy_bytes(java, &original, 6)?;
            let copy = java.env.cast_local::<JByteArray>(copy)?;
            java.env.convert_byte_array(&copy)
        })?;
        assert_eq!(bytes, [0, 1, 127, 128, 255, 0]);
        let start = source.with_level_java(minimum_y)?;
        let result = source.with_level(&other.dimension, |nested| {
            let expected = nested.position()?.min_y;
            assert_ne!(expected, start);
            assert!(!nested.with_source_java(is_player)?);
            nested.with_level_java(|java, level| {
                assert_eq!(minimum_y(java, level)?, expected);
                parse_int(java, value)
            })
        })?;
        assert_eq!(original, source.dimension()?);
        return Ok(result.expect("Nether stays loaded"));
    }
    if let Some(value) = args.strip_prefix("generated ") {
        let current = source.dimension()?;
        let result = source.with_level(&current, |nested| {
            nested.with_java(|java| {
                let parsed = parse_int(java, value)?;
                absolute(java, parsed)
            })
        })?;
        return Ok(result.expect("the source level stays loaded"));
    }
    if args == "utf16" {
        source.reply_utf16(&[], 0x123456)?;
        source.reply_utf16(&[0xd83d, 0, 0xde00, 0xd83d, 0xde00], 0xff12_3456)?;
        source.reply("β\0😀", 0x654321)?;
        return Ok(1);
    }
    if args == "styled" {
        exercise_chat(source)?;
        return Ok(1);
    }
    if args == "player" {
        assert!(source.with_source_java(is_player)?);
        exercise_player(source)?;
        return Ok(1);
    }
    #[cfg(feature = "entities")]
    if let Some(mode) = args.strip_prefix("updates ") {
        exercise_updates(source, mode)?;
        return Ok(1);
    }
    #[cfg(feature = "blocks")]
    if let Some(expected) = args.strip_prefix("sections ") {
        return compare_sections(source, expected);
    }
    assert!(!source.with_source_java(is_player)?);
    assert!(source.player_name()?.is_none());
    assert!(
        source
            .held_item(fabric::server::player::Hand::Main)?
            .is_none()
    );
    assert_eq!(source.give_item("stone", 1)?, 0);
    assert!(source.player_id()?.is_none());
    assert!(!source.teleport_player(0., 100., 0.)?);
    assert!(!source.teleport_player(f64::NAN, 1., 2.)?);
    assert!(source.has_permission("rustfabric:commands.bulk")?);
    assert!(!source.dimension()?.is_empty());
    exercise_levels(source)?;
    match args {
        #[cfg(feature = "entities")]
        "entities" => {
            exercise_entities(source)?;
            println!("rf:server-entities-ok");
            return Ok(1);
        }
        "" => {
            println!("rf:server-commands-empty");
            return Ok(1);
        }
        "  space  β" => {
            println!("rf:server-commands-spaces");
            return Ok(1);
        }
        _ => assert_eq!(args, "alpha β  γ"),
    }
    #[cfg(feature = "blocks")]
    exercise_blocks(source)?;
    source.reply("server commands passed", 0x55ff55)?;
    source.reply_styled(&[
        Span {
            text: "⛏ 🟨",
            color: Some(0x123456),
        },
        Span {
            text: " command",
            color: None,
        },
    ])?;
    exercise_chat(source)?;
    println!("rf:server-commands-ok");
    Ok(1)
}

fn exercise_levels(source: &mut Context) -> Result<()> {
    let current = source.dimension()?;
    let pos = source.position()?;
    let levels = source.levels()?;
    assert!(levels.iter().any(|level| level.dimension == current));
    for descriptor in levels {
        assert!(!descriptor.dimension_type.is_empty());
        let key = &descriptor.dimension;
        let seen = source.with_level(key, |level| {
            assert_eq!(level.dimension()?, *key);
            let scoped = level.position()?;
            assert_eq!([scoped.x, scoped.y, scoped.z], [pos.x, pos.y, pos.z]);
            let nested = level.with_level(&current, |original| original.dimension())?;
            assert_eq!(nested.as_ref(), Some(&current));
            level.dimension()
        })?;
        assert_eq!(seen.as_ref(), Some(key));
        assert_eq!(source.dimension()?, current);
    }
    for absent in ["bad dimension", "rustfabric:absent"] {
        assert!(
            source
                .with_level::<()>(absent, |_| panic!("unloaded level"))?
                .is_none()
        );
    }
    Ok(())
}

// The mock player has no packet connection. Send chat from the server source.
fn exercise_chat(source: &mut Context<'_, '_>) -> Result<()> {
    use fabric::server::chat::{Click, RichSpan};
    source.reply_rich(&[
        RichSpan::new("🪓")
            .color(0xffff55)
            .hover("Ω", None)
            .click(Click::Copy("🚀")),
        RichSpan::new(" greet")
            .hover_styled(&[])
            .italic()
            .click(Click::Suggest("/say hello")),
        RichSpan::new(" help")
            .hover_styled(&[
                Span {
                    text: "Click ",
                    color: None,
                },
                Span {
                    text: "🛠",
                    color: Some(0x55ff55),
                },
            ])
            .underlined()
            .click(Click::Run("/help")),
        RichSpan::new("!")
            .strikethrough()
            .bold()
            .hover("end", Some(0x55ff55)),
        RichSpan::new(" key")
            .hover_translatable("block.minecraft.stone")
            .click(Click::Copy("minecraft:stone")),
        RichSpan::translatable("biome.minecraft.desert")
            .color(0xff55ff)
            .hover("minecraft:desert", None),
    ])
}

fn exercise_player(source: &mut Context<'_, '_>) -> Result<()> {
    use fabric::server::player::Hand;
    assert!(source.config_dir()?.is_absolute());
    assert!(!source.set_flying(true)?);
    assert!(source.game_time()? >= 0);
    assert_eq!(source.player_name()?.as_deref(), Some("test-mock-player"));
    assert!(source.online_player_id("unknown_actor")?.is_none());
    assert!(source.held_item(Hand::Main)?.is_none());
    assert!(source.held_item(Hand::Off)?.is_none());
    assert_eq!(
        source.item_name("minecraft:wooden_axe")?.as_deref(),
        Some("Wooden Axe")
    );
    assert!(source.item_name("rustfabric:missing")?.is_none());
    assert!(source.item_name("example:bad id")?.is_none());
    let items = source.items()?;
    assert!(items.id("minecraft:wooden_axe").is_some());
    assert!(items.id("unknown:item").is_none());
    assert!(std::ptr::eq(source.items()?, items));
    assert_eq!(source.give_item("unknown:item", 1)?, 0);
    assert_eq!(source.give_item("stone", 65)?, 0);
    assert_eq!(source.give_item("wooden_axe", 1)?, 1);
    assert_eq!(
        source.held_item(Hand::Main)?.as_deref(),
        Some("minecraft:wooden_axe")
    );
    assert_eq!(source.give_item("dirt", 8)?, 8);
    Ok(())
}

#[cfg(feature = "entities")]
fn exercise_updates(source: &mut Context<'_, '_>, mode: &str) -> Result<()> {
    use fabric::server::{
        blocks::{BlockEntities, BlockPos, Edits, Volume},
        commands::BlockUpdates,
    };
    let origin = source.position()?;
    let pos = BlockPos::new(
        origin.x.floor() as i32,
        origin.y.floor() as i32,
        origin.z.floor() as i32,
    );
    let region = Volume { min: pos, max: pos };
    let air = source.block_state("air")?.unwrap();
    let power = source.block_state("redstone_block")?.unwrap();
    let mut edits = Edits::default();
    let quiet = BlockUpdates {
        neighbors: false,
        on_place: false,
        entity_ai: false,
        ..Default::default()
    };
    match mode {
        "tag" => {
            let above = BlockPos::new(pos.x, pos.y + 1, pos.z);
            let copy = source.snapshot_with_entities(Volume {
                min: above,
                max: above,
            })?;
            let old = source.snapshot_with_entities(region)?;
            assert_ne!(copy.entities, old.entities);
            let chest = source.block_state("chest")?.unwrap();
            assert_eq!(old.states, [chest.raw()]);
            edits.push(pos, chest);
            source.with_block_updates(quiet, |nested| {
                let prior = nested.apply_with_entities(&edits, &copy.entities)?;
                assert_eq!(prior.states, old.states);
                assert_eq!(prior.entities, old.entities);
                Ok(())
            })?;
            assert_eq!(
                source.snapshot_with_entities(region)?.entities,
                copy.entities
            );
        }
        "quiet" | "entities" => {
            edits.push(pos, power);
            let level = source.dimension()?;
            source.with_block_updates(quiet, |nested| {
                let old = nested
                    .with_level(&level, |child| {
                        if mode == "entities" {
                            Ok(child
                                .apply_with_entities(&edits, &BlockEntities::default())?
                                .states)
                        } else {
                            child.apply(&edits)
                        }
                    })?
                    .unwrap();
                assert_eq!(old, [air.raw()]);
                Ok(())
            })?;
            assert_eq!(source.snapshot(region)?, [power.raw()]);
        }
        "validate" => {
            edits.push(pos, source.block_state("torch")?.unwrap());
            let validate = BlockUpdates {
                validate: true,
                ..quiet
            };
            source.with_block_updates(validate, |nested| {
                assert_eq!(nested.apply(&edits)?, [-1]);
                Ok(())
            })?;
        }
        "normal" => {
            edits.push(pos, power);
            source.with_block_updates(quiet, |outer| {
                outer.with_block_updates(BlockUpdates::default(), |normal| {
                    assert_eq!(normal.apply(&edits)?, [air.raw()]);
                    Ok(())
                })?;
                let mut undo = Edits::default();
                undo.push(pos, air);
                assert_eq!(outer.apply(&undo)?, [power.raw()]);
                Ok(())
            })?;
            assert_eq!(source.snapshot(region)?, [air.raw()]);
        }
        "emit" => {
            edits.push(pos, source.block_state("glowstone")?.unwrap());
            let light = BlockUpdates {
                check_light: true,
                ..quiet
            };
            source.with_block_updates(light, |scope| {
                assert_eq!(scope.apply(&edits)?, [air.raw()]);
                Ok(())
            })?;
        }
        "undo" => {
            edits.push(pos, air);
            assert_eq!(source.apply(&edits)?, [power.raw()]);
        }
        "destroy" | "suppress" => {
            use fabric::server::blocks::BlockDrops;
            let drops = if mode == "destroy" {
                BlockDrops::Spawn
            } else {
                BlockDrops::Suppress
            };
            let old = source.snapshot(region)?[0];
            let rows =
                source.destroy_blocks(&[[pos.x, pos.y, pos.z], [pos.x, pos.y, pos.z]], drops)?;
            assert_eq!(rows.stopped, None);
            assert_eq!(rows.states, [old, -1]);
            assert!(rows.entities.is_empty());
        }
        _ => panic!("unknown test case {mode}"),
    }
    Ok(())
}

#[cfg(feature = "entities")]
fn exercise_entities(source: &mut Context<'_, '_>) -> Result<()> {
    use fabric::server::blocks::{BlockEntities, BlockPos, Edits, StateId, Volume};
    let pos = source.position()?;
    let a = BlockPos::new(
        pos.x.floor() as i32,
        pos.y.floor() as i32,
        pos.z.floor() as i32,
    );
    let b = BlockPos::new(a.x, a.y + 1, a.z);
    let volume = Volume { min: a, max: b };
    let snapshot = source.snapshot_with_entities(volume)?;
    let chest = StateId::from_raw(snapshot.states[0]).unwrap();
    assert_eq!(snapshot.entities.len(), 1);
    // A sparse read with intervening invalid and untagged positions must
    // preserve original order, including repeated chest payloads.
    let xyz = |p: BlockPos| [p.x, p.y, p.z];
    let points = [xyz(b), xyz(a), [0, i32::MAX, 0], xyz(b), xyz(a)];
    let empty = source.snapshot_points_with_entities(&[])?;
    assert!(empty.states.is_empty() && empty.entities.is_empty());
    assert_eq!(empty.next_row, None);
    let ordered = source.snapshot_points_with_entities(&points[1..])?;
    assert_eq!(
        ordered.states,
        [chest.raw(), -1, snapshot.states[1], chest.raw()]
    );
    assert_eq!(ordered.next_row, None);
    assert_eq!(ordered.entities.len(), 2);
    assert_eq!(ordered.entities.get(0), snapshot.entities.get(0));
    assert_eq!(ordered.entities.get(3), snapshot.entities.get(0));
    let plain = source.snapshot_points_with_entities(&points[..1])?;
    assert_eq!(plain.states, [snapshot.states[1]]);
    assert!(plain.entities.is_empty());
    let too_many = vec![xyz(a); fabric::server::blocks::MAX_BATCH + 1];
    assert!(source.snapshot_points_with_entities(&too_many).is_err());
    assert_eq!(
        source
            .snapshot_points_with_entities(&points[1..2])?
            .entities,
        snapshot.entities
    );
    let stone = source.block_state("stone")?.unwrap();
    let mut edits = Edits::default();
    edits.push(a, stone);
    edits.push(b, chest);
    let mut malformed = BlockEntities::default();
    malformed.insert(1, std::sync::Arc::from([10, 0, 0, 1]))?;
    assert!(source.apply_with_entities(&edits, &malformed).is_err());
    assert_eq!(
        source.snapshot_with_entities(volume)?.entities,
        snapshot.entities
    );

    edits.clear();
    edits.push(b, stone);
    edits.push(a, stone);
    let empty = BlockEntities::default();
    let prefix = source.apply_entity_window(&edits, &empty, 0, 1)?;
    assert_eq!(prefix.next_row, Some(1));
    assert_eq!(prefix.states, [snapshot.states[1]]);
    assert_eq!(
        source.snapshot_with_entities(volume)?.entities,
        snapshot.entities
    );
    let stopped = source.apply_entity_window(&edits, &empty, 1, 1)?;
    assert!(stopped.states.is_empty());
    assert_eq!(stopped.next_row, Some(1));
    let old = source.apply_entity_window(&edits, &empty, 1, snapshot.entities.encoded_len())?;
    assert_eq!(old.next_row, None);
    assert_eq!(old.states, [chest.raw()]);
    assert_eq!(old.entities, snapshot.entities);
    assert!(source.snapshot_with_entities(volume)?.entities.is_empty());
    edits.clear();
    edits.push(a, chest);
    edits.push(b, chest);
    let mut entities = old.entities;
    entities.insert(1, entities.get(0).unwrap().clone())?;
    assert!(
        source
            .apply_with_entities(&edits, &entities)?
            .next_row
            .is_none()
    );
    let after = source.snapshot_with_entities(volume)?;
    assert_eq!(after.states, [chest.raw(), chest.raw()]);
    assert_eq!(after.entities, entities);

    // The third write sees the tag created by the second write. A pre-scan
    // of only the initial world contents cannot preserve this behavior.
    edits.clear();
    edits.push(a, stone);
    edits.push(a, chest);
    edits.push(a, stone);
    let mut incoming = BlockEntities::default();
    incoming.insert(1, entities.get(0).unwrap().clone())?;
    let prior =
        source.apply_entity_window(&edits, &incoming, 0, snapshot.entities.encoded_len())?;
    assert_eq!(prior.next_row, Some(2));
    assert_eq!(prior.states, [chest.raw(), stone.raw()]);
    assert_eq!(prior.entities, snapshot.entities);
    assert_eq!(source.snapshot_with_entities(volume)?.entities, entities);

    // A single tagged edit after 255 holes at the same coordinate must
    // capture the previous chest data at its original row.
    edits.clear();
    for _ in 0..256 {
        edits.push(a, chest);
    }
    incoming.clear();
    incoming.insert(255, entities.get(0).unwrap().clone())?;
    let sparse = source.apply_with_entities(&edits, &incoming)?;
    assert_eq!(sparse.next_row, None);
    assert_eq!(sparse.states.len(), 256);
    assert!(sparse.states[..255].iter().all(|&state| state == -1));
    assert_eq!(sparse.states[255], chest.raw());
    assert_eq!(sparse.entities, incoming);
    assert_eq!(source.snapshot_with_entities(volume)?.entities, entities);

    use fabric::server::blocks::{BlockDrops, DestroyStop};
    let quiet = BlockDrops::Suppress;
    assert!(source.destroy_blocks(&too_many, quiet).is_err());
    assert!(source.destroy_blocks(&[], quiet)?.states.is_empty());
    let stopped = source.destroy_blocks_with_budget(&[xyz(a)], quiet, 0)?;
    assert_eq!(stopped.stopped, Some(DestroyStop::EntityLimit));
    assert!(stopped.states.is_empty());
    let points = [[0, i32::MAX, 0], xyz(a), xyz(a), xyz(b)];
    let prefix =
        source.destroy_blocks_with_budget(&points, quiet, snapshot.entities.encoded_len())?;
    assert_eq!(prefix.stopped, Some(DestroyStop::EntityLimit));
    assert_eq!(prefix.states, [-1, chest.raw(), -1]);
    assert_eq!(prefix.entities.len(), 1);
    assert_eq!(prefix.entities.get(1), snapshot.entities.get(0));
    let rest = source.destroy_blocks(&points[prefix.states.len()..], quiet)?;
    assert_eq!(rest.stopped, None);
    assert_eq!(rest.states, [chest.raw()]);
    assert_eq!(rest.entities, snapshot.entities);
    edits.clear();
    edits.push(a, chest);
    edits.push(b, chest);
    let restored = source.apply_with_entities(&edits, &entities)?;
    assert_eq!(restored.next_row, None);
    assert_eq!(source.snapshot_with_entities(volume)?.entities, entities);
    Ok(())
}

#[cfg(feature = "blocks")]
fn exercise_blocks(source: &mut Context<'_, '_>) -> Result<()> {
    use fabric::server::blocks::{BlockPos, Edits, Volume};
    let pos = source.position()?;
    let start = BlockPos::new(
        pos.x.floor() as i32,
        pos.y.floor() as i32,
        pos.z.floor() as i32,
    );
    let end = BlockPos::new(start.x + 1, start.y, start.z);
    let region = Volume {
        min: start,
        max: end,
    };
    let old = source.snapshot(region)?;
    let stone = source.block_state("stone")?.unwrap();
    assert!(source.state_traits(stone)?.unwrap().legacy_solid);
    let air = source.block_state("air")?.unwrap();
    assert!(source.state_traits(air)?.unwrap().air);
    let water = source.block_state("water")?.unwrap();
    assert!(source.state_traits(water)?.unwrap().liquid);
    let chest = source.block_state("chest")?.unwrap();
    assert!(source.state_traits(chest)?.unwrap().block_entity);
    let blocks = source.blocks()?;
    assert!(blocks.id("minecraft:stone").is_some());
    assert!(std::ptr::eq(blocks, source.blocks()?));
    let oak = source.block_state("oak_log[axis=x]")?.unwrap();
    assert_eq!(source.block_name(oak)?, "minecraft:oak_log[axis=x]");
    assert!(source.block_properties("rustfabric:missing")?.is_none());
    assert!(source.block_properties("bad:key!")?.is_none());
    assert!(source.block_properties("stone")?.unwrap().is_empty());
    let properties = source.block_properties("minecraft:oak_log")?.unwrap();
    assert_eq!(properties.len(), 1);
    assert_eq!(properties[0].name, "axis");
    assert_eq!(properties[0].values, ["x", "y", "z"]);
    assert!(source.block_state("invalid:no_such_state")?.is_none());
    let mut edits = Edits::default();
    edits.push(start, stone);
    edits.push(end, oak);
    assert_eq!(source.apply(&edits)?, old);
    assert_eq!(source.snapshot(region)?, [stone.raw(), oak.raw()]);
    assert_eq!(source.apply(&edits)?, [-1, -1]);
    #[cfg(feature = "transfers")]
    exercise_transfers(source, region)?;
    #[cfg(feature = "transfers")]
    exercise_biomes(source, region)?;
    Ok(())
}

#[cfg(feature = "transfers")]
fn exercise_biomes(
    source: &mut Context<'_, '_>,
    region: fabric::server::blocks::Volume,
) -> Result<()> {
    use fabric::server::{
        biomes::{Biome, BiomeEdits},
        blocks::{BlockPos, Volume},
    };
    let keys = source.biomes()?;
    let find = |key: &str| {
        keys.iter()
            .find(|candidate| candidate.key() == key)
            .unwrap()
    };
    let first = find("minecraft:desert");
    let second = find("minecraft:badlands");
    let saved = source.snapshot_biomes(region)?;
    assert_eq!(saved.len(), 2);
    let before = saved.get(0).unwrap();
    let neighbor = saved.get(1).unwrap();
    let blocks = source.snapshot(region)?;

    // Bad palette entries reject the entire batch before the first edit.
    let mut edits = BiomeEdits::default();
    assert!(source.apply_biomes(&edits)?.unwrap().is_empty());
    edits.push(region.min, first)?;
    edits.push(region.max, &Biome::from_key("rustfabric:missing").unwrap())?;
    assert!(source.apply_biomes(&edits)?.is_none());
    assert!(source.snapshot_biomes(region)?.iter().eq(saved.iter()));

    // Repeated positions see each previous edit, including no-op writes.
    edits.clear();
    let outside = BlockPos::new(region.min.x, i32::MAX, region.min.z);
    edits.push(region.min, first)?;
    edits.push(outside, first)?;
    edits.push(region.min, first)?;
    edits.push(region.min, second)?;
    let result = source.apply_biomes(&edits)?.unwrap();
    assert!(
        result
            .iter()
            .eq([Some(before), None, Some(first), Some(first)])
    );
    let current = source.snapshot_biomes(region)?;
    assert!(current.iter().eq([Some(second), Some(neighbor)]));
    assert!(
        source
            .snapshot_biomes(Volume {
                min: outside,
                max: outside
            })?
            .palette()
            .is_empty()
    );
    assert!(
        source
            .snapshot_biomes(Volume {
                min: outside,
                max: region.min
            })
            .is_err()
    );

    edits.clear();
    edits.push(region.min, before)?;
    assert_eq!(source.apply_biomes(&edits)?.unwrap().get(0), Some(second));
    assert!(source.snapshot_biomes(region)?.iter().eq(saved.iter()));
    assert_eq!(source.snapshot(region)?, blocks);
    Ok(())
}

#[cfg(feature = "transfers")]
fn exercise_transfers(
    source: &mut Context<'_, '_>,
    region: fabric::server::blocks::Volume,
) -> Result<()> {
    use fabric::server::blocks::{BlockPos, Edits, Volume};
    let stone = source.block_state("stone")?.unwrap();
    let oak = source.block_state("oak_log[axis=x]")?.unwrap();
    let mut words = [i32::MIN; 6];
    assert!(source.snapshot_into(region, &mut words).is_err());
    assert!(source.snapshot_into(region, &mut words[..1]).is_err());
    source.snapshot_into(region, &mut words[2..4])?;
    assert_eq!(words[2..4], [stone.raw(), oak.raw()]);
    let xyz = |p: BlockPos| [p.x, p.y, p.z];
    let coords = [
        xyz(region.min),
        xyz(region.max),
        [0, i32::MAX, 0],
        xyz(region.min),
        xyz(region.max),
    ];
    source.snapshot_points_into(&[], &mut [])?;
    assert!(
        source
            .snapshot_points_into(&coords, &mut words[..3])
            .is_err()
    );
    source.snapshot_points_into(&coords[1..], &mut words[1..5])?;
    assert_eq!(
        words,
        [i32::MIN, oak.raw(), -1, stone.raw(), oak.raw(), i32::MIN]
    );
    let mut edits = Edits::default();
    source.apply_into(&edits, &mut [])?;
    edits.push(region.min, oak);
    edits.push(region.min, oak);
    edits.push(region.min, stone);
    edits.push(BlockPos::new(0, i32::MAX, 0), stone);
    assert!(source.apply_into(&edits, &mut words[..3]).is_err());
    source.apply_into(&edits, &mut words[1..5])?;
    assert_eq!(words, [i32::MIN, stone.raw(), -1, oak.raw(), -1, i32::MIN]);
    assert_eq!(source.apply(&edits)?, words[1..5]);
    let min = region.min;
    let section = Volume {
        min,
        max: BlockPos::new(min.x + 15, min.y + 15, min.z + 15),
    };
    let mut section_words = vec![i32::MIN; 4096];
    source.snapshot_into(section, &mut section_words)?;
    assert_eq!(section_words, source.snapshot(section)?);
    Ok(())
}

#[cfg(feature = "blocks")]
fn compare_sections(source: &mut Context<'_, '_>, expected: &str) -> Result<i32> {
    use fabric::server::blocks::{BlockPos, Volume};
    let pos = source.position()?;
    let min = BlockPos::new(
        pos.x.floor() as i32,
        pos.y.floor() as i32,
        pos.z.floor() as i32,
    );
    let volume = Volume {
        min,
        max: BlockPos::new(min.x + 18, min.y + 16, min.z + 22),
    };
    let states = source.snapshot(volume)?;
    let oracle = expected
        .split_ascii_whitespace()
        .map(|value| value.parse::<i32>().unwrap());
    assert!(
        states.iter().copied().eq(oracle),
        "snapshot disagrees with ServerLevel"
    );
    #[cfg(feature = "transfers")]
    {
        let mut native = vec![i32::MIN; states.len()];
        source.snapshot_into(volume, &mut native)?;
        assert_eq!(native, states);
    }
    Ok(1)
}
