//! Probe real Fabric callbacks beyond the Minecraft and MinecraftServer roots.
use fabric::client::event::{
    ClientChunkEvents, ClientCommandRegistrationCallback, ClientHotbarScrollEvents,
    ClientLevelEvents, ClientPlayConnectionEvents, ClientReceiveMessageEvents,
    ClientSendMessageEvents, ClientTickEvents, ScreenEvents, ServerboundPlayChannelEvents,
};
use fabric::event::{
    EntityElytraEvents, EntitySleepEvents, PlayerBlockBreakEvents, ServerChunkEvents,
    ServerEntityEvents, ServerLevelEvents, ServerPlayConnectionEvents, ServerPlayerEvents,
    ServerTickEvents,
};
use std::sync::atomic::{AtomicU32, Ordering};

const LEVEL: u32 = 1;
const CHUNK: u32 = 2;
const LEVEL_TICK: u32 = 4;
const ENTITY: u32 = 8;
const PLAYER: u32 = 16;
const SERVER_JOIN: u32 = 32;
const SCREEN: u32 = 64;
const CLIENT_JOIN: u32 = 128;
const CLIENT_LEVEL: u32 = 256;
const CLIENT_TICK: u32 = 512;
const CLIENT_CHUNK: u32 = 1024;
const ALLOW: u32 = 2048;
const ALL_VOTES: u32 = 4096;
const SCROLL: u32 = 8192;
const BLOCK: u32 = 16384;
const ELYTRA: u32 = 1 << 15;
const CUSTOM_FLIGHT: u32 = 1 << 16;
const BED: u32 = 1 << 17;
const CHANNELS: u32 = 1 << 18;
const ANONYMOUS: u32 = 1 << 19;
const PROFILE: u32 = 1 << 20;
const COMMANDS: u32 = 1 << 21;
const CHAT_CANCELED: u32 = 1 << 22;
const COMMAND_CANCELED: u32 = 1 << 23;
const SHARPNESS_LOADED: u32 = 1 << 24;
static SEEN: AtomicU32 = AtomicU32::new(0);
fn mark(flag: u32) {
    SEEN.fetch_or(flag, Ordering::Release);
}
fn first(flag: u32) -> bool {
    SEEN.fetch_or(flag, Ordering::AcqRel) & flag == 0
}
fn require(flags: u32) {
    let seen = SEEN.load(Ordering::Acquire);
    assert_eq!(flags & !seen, 0, "missing Fabric callbacks, saw {seen:#x}");
}
pub fn check_server() {
    require(LEVEL | CHUNK | LEVEL_TICK | SHARPNESS_LOADED);
}
pub fn check_client() {
    require(
        ENTITY
            | SHARPNESS_LOADED
            | PLAYER
            | SERVER_JOIN
            | SCREEN
            | CLIENT_JOIN
            | CLIENT_LEVEL
            | CLIENT_TICK
            | CLIENT_CHUNK
            | ALLOW
            | ALL_VOTES
            | CHAT_CANCELED
            | COMMAND_CANCELED
            | SCROLL
            | BLOCK
            | ELYTRA
            | CUSTOM_FLIGHT
            | BED
            | CHANNELS
            | ANONYMOUS
            | PROFILE
            | COMMANDS,
    );
}

fn sleep_decisions() {
    use fabric::event::EventResult::{Allow, Deny, Pass};
    use fabric::minecraft::{BedSleepingProblem, Direction};

    EntitySleepEvents::MODIFY_WAKE_UP_POSITION.register(|_, pos, _, wake| {
        if pos.y()? != 64 {
            return Ok(wake);
        }
        Ok(wake.is_none().then_some([0.5, 65.0, -1.5]))
    });
    EntitySleepEvents::MODIFY_WAKE_UP_POSITION.register_local(|_, pos, _, wake| {
        if pos.y()? != 64 {
            return Ok(wake);
        }
        match wake {
            Some([0.5, 65.0, -1.5]) => Ok(Some([2.5, 66.0, 3.5])),
            None => Ok(None),
            _ => panic!("wrong intermediate wake position"),
        }
    });
    EntitySleepEvents::ALLOW_BED.register(|_, pos, _, vanilla| {
        Ok(if !vanilla && pos.y()? == 64 {
            Deny
        } else {
            Pass
        })
    });
    EntitySleepEvents::ALLOW_BED.register(|_, pos, _, vanilla| {
        if pos.y()? != 64 {
            return Ok(Pass);
        }
        assert!(vanilla);
        Ok(Allow)
    });
    EntitySleepEvents::ALLOW_NEARBY_MONSTERS.register(|_, pos, vanilla| {
        Ok(if vanilla && pos.y()? == 64 {
            Allow
        } else {
            Pass
        })
    });
    EntitySleepEvents::ALLOW_SLEEPING
        .register(|_, pos| Ok((pos.y()? == 64).then_some(BedSleepingProblem::NotSafe)));
    EntitySleepEvents::ALLOW_SLEEPING.register(|_, pos| {
        assert_ne!(pos.y()?, 64);
        Ok(None)
    });
    EntitySleepEvents::MODIFY_SLEEPING_DIRECTION.register(|_, pos, direction| {
        if pos.y()? != 64 {
            return Ok(direction);
        }
        Ok(direction.is_none().then_some(Direction::East))
    });
    EntitySleepEvents::MODIFY_SLEEPING_DIRECTION.register(|_, pos, direction| {
        if pos.y()? != 64 {
            return Ok(direction);
        }
        assert!(matches!(direction, None | Some(Direction::East)));
        Ok(direction.is_none().then_some(Direction::West))
    });
}

fn pick_items() {
    use fabric::event::PlayerPickItemEvents;
    PlayerPickItemEvents::BLOCK.register(|player, _, _, include| {
        if include {
            player.main_hand_item().map(Some)
        } else {
            Ok(None)
        }
    });
    PlayerPickItemEvents::BLOCK.register(|player, pos, _, include| {
        assert!(!include, "a non-null picked stack must stop the search");
        if pos.y()? == 64 {
            player.offhand_item().map(Some)
        } else {
            Ok(None)
        }
    });
    PlayerPickItemEvents::ENTITY.register(|player, entity, include| {
        if include && entity.is_alive()? {
            player.main_hand_item().map(Some)
        } else {
            Ok(None)
        }
    });
}

fn item_decisions() {
    use fabric::event::{EnchantmentEvents, EventResult, ItemClickBehaviorCallback, TriState};
    use fabric::item::EnchantingContext;
    use fabric::minecraft::ClickAction;

    ItemClickBehaviorCallback::EVENT.register(|hovered, slot, held, cursor, action, player| {
        if action != ClickAction::Primary || slot.container_slot()? != 12 {
            return Ok(EventResult::Pass);
        }
        assert_eq!(slot.item()?.count()?, hovered.count()?);
        assert_eq!(cursor.stack()?.count()?, held.count()?);
        assert!(slot.is_active()? && slot.may_place(held)? && slot.may_pickup(player)?);
        assert!(slot.allow_modification(player)?);
        // Respect a rejecting cursor before changing the hovered slot.
        if !cursor.set(hovered)? {
            assert_eq!(cursor.stack()?.count()?, held.count()?);
            return Ok(EventResult::Deny);
        }
        assert_eq!(cursor.stack()?.count()?, hovered.count()?);
        slot.set_by_player_with_item_stack_item_stack(held, hovered)?;
        assert_eq!(slot.item()?.count()?, held.count()?);
        Ok(EventResult::Deny)
    });
    ItemClickBehaviorCallback::EVENT.register(|_, slot, _, _, action, _| {
        if slot.container_slot()? != 12 {
            return Ok(EventResult::Pass);
        }
        assert_eq!(action, ClickAction::Secondary);
        Ok(EventResult::Allow)
    });
    const SHARPNESS: &str = "minecraft:sharpness";
    EnchantmentEvents::MODIFY_WITH_LOOKUP.register(|key, builder, _, _| {
        let id = key.identifier()?;
        if id.to_string()? == SHARPNESS {
            let preview = builder.build(&id)?;
            assert_eq!((preview.min_level()?, preview.max_level()?), (1, 5));
            assert_eq!((preview.min_cost(2)?, preview.max_cost(2)?), (12, 32));
            assert_eq!((preview.weight()?, preview.anvil_cost()?), (10, 1));
            mark(SHARPNESS_LOADED);
        }
        Ok(())
    });
    EnchantmentEvents::ALLOW_ENCHANTING.register(|enchantment, target, context| {
        let allow = target.count()? == 2
            && context == EnchantingContext::Primary
            && enchantment.is_bound()?
            && enchantment.registered_name()? == SHARPNESS;
        Ok(TriState::from(allow.then_some(true)))
    });
    EnchantmentEvents::ALLOW_ENCHANTING.register(|enchantment, target, context| {
        if target.count()? != 2
            || !enchantment.is_bound()?
            || enchantment.registered_name()? != SHARPNESS
        {
            return Ok(TriState::Default);
        }
        assert_eq!(context, EnchantingContext::Acceptable);
        Ok(TriState::False)
    });
}

fn creative_output() {
    use fabric::event::CreativeModeTabEvents;
    use fabric::item::CreativeTabVisibility;

    CreativeModeTabEvents::MODIFY_OUTPUT_ALL.register(|_, output| {
        if !output.should_show_op_restricted_items()? || output.enabled_features()?.is_empty()? {
            return Ok(());
        }
        let display = output.display_stacks()?;
        if let [single] = display.as_slice()
            && single.damage_value()? == 13
            && output.search_tab_stacks()?.is_empty()
        {
            output.accept(single, CreativeTabVisibility::SearchTabOnly)?;
            assert_eq!(output.search_tab_stacks()?.len(), 1);
        }
        Ok(())
    });
    CreativeModeTabEvents::MODIFY_OUTPUT_ALL.register_local(|_, output| {
        if output.should_show_op_restricted_items()? {
            let entries = output.search_tab_stacks()?;
            if let [single] = entries.as_slice()
                && single.damage_value()? == 13
            {
                single.set_damage_value(14)?;
            }
        }
        Ok(())
    });
}

pub fn common() {
    use fabric::event::ServerMessageDecoratorEvent;
    ServerMessageDecoratorEvent::EVENT.register(|sender, message| {
        let trigger = if sender.is_some() {
            "rf-playerrf-middlerf-leaf"
        } else {
            "rf-nullrf-middlerf-leaf"
        };
        if message.string()? == trigger {
            return Ok(message.siblings()?.pop());
        }
        Ok(None)
    });
    ServerMessageDecoratorEvent::EVENT.register_local(|_, message| {
        if message.string()? == "rf-middlerf-leaf" {
            return Ok(message.siblings()?.pop());
        }
        Ok(None)
    });
    creative_output();
    item_decisions();
    pick_items();
    sleep_decisions();
    // Both stopping policies must suppress later listeners inside Rust.
    EntityElytraEvents::ALLOW.register(|entity| {
        if entity.is_alive()? {
            mark(ELYTRA);
        }
        Ok(false)
    });
    EntityElytraEvents::ALLOW.register(|_| panic!("flight veto was ignored"));
    EntityElytraEvents::CUSTOM.register(|_, tick| Ok(tick));
    EntityElytraEvents::CUSTOM.register(|_, tick| {
        assert!(!tick);
        mark(CUSTOM_FLIGHT);
        Ok(false)
    });
    EntitySleepEvents::SET_BED_OCCUPATION_STATE.register(|entity, pos, state, occupied| {
        if entity.is_alive()? && state.is_air()? && pos.y()? == 64 {
            mark(BED);
        }
        Ok(occupied)
    });
    ServerLevelEvents::LOAD.register(|server, level| {
        assert!(!level.is_client_side()?);
        assert_eq!(server.server_version()?, level.server()?.server_version()?);
        mark(LEVEL);
        Ok(())
    });
    ServerChunkEvents::CHUNK_LOAD.register(|level, chunk, _generated| {
        if first(CHUNK) {
            assert!(!level.is_client_side()?);
            let pos = chunk.pos()?;
            assert_eq!(pos.max_block_x()? - pos.min_block_x()?, 15);
        }
        Ok(())
    });
    ServerTickEvents::END_LEVEL_TICK.register(|level| {
        if first(LEVEL_TICK) {
            assert!(!level.is_client_side()?);
        }
        Ok(())
    });
    ServerEntityEvents::ENTITY_LOAD.register(|entity, level| {
        if first(ENTITY) {
            assert!(!level.is_client_side()?);
            assert!(entity.position()?.is_finite()?);
        }
        Ok(())
    });
    ServerPlayerEvents::JOIN.register_local(|player| {
        let name = player.name()?.string()?;
        let actor = fabric::server::commands::with_server_player(player, |source| {
            assert!(source.player_id()?.is_some());
            source.player_name()
        })?;
        assert_eq!(actor, Some(Some(name)));
        assert!(!player.name()?.string()?.is_empty());
        assert!(player.food_data()?.food_level()? >= 0);
        mark(PLAYER);
        Ok(())
    });
    ServerPlayConnectionEvents::JOIN.register_local(|listener, _sender, server| {
        use fabric::event::TriState;
        crate::protocol::check_peer(listener)?;
        listener.with_java(|java, _| {
            assert_eq!(
                TriState::from_system_property(java, "java.specification.version")?,
                TriState::False
            );
            Ok(())
        })?;
        assert!(!listener.player()?.name()?.string()?.is_empty());
        assert_eq!(server.server_version()?, "26.4.1");
        mark(SERVER_JOIN);
        Ok(())
    });
    PlayerBlockBreakEvents::BEFORE.register(|level, player, pos, state, block_entity| {
        if level.is_client_side()? {
            assert!(block_entity.is_none());
            assert!(player.is_alive()?);
            assert_eq!(level.block_state(pos)?.is_air()?, state.is_air()?);
            mark(BLOCK);
        }
        Ok(true)
    });
}

fn message_modifiers() {
    ClientReceiveMessageEvents::MODIFY_GAME.register(|message, overlay| {
        if overlay && message.string()? == "rf-rootrf-styled" {
            return Ok(message.siblings()?.pop());
        }
        Ok(None)
    });
    ClientReceiveMessageEvents::MODIFY_GAME.register_local(|message, overlay| {
        if overlay {
            assert_ne!(message.string()?, "rf-rootrf-styled");
        }
        Ok(None)
    });
    ClientReceiveMessageEvents::MODIFY_TITLE.register(|message| {
        if message.string()? == "rf-rootrf-styled" {
            return Ok(message.siblings()?.pop());
        }
        Ok(None)
    });
    ClientReceiveMessageEvents::MODIFY_SUBTITLE.register(|message| {
        if message.string()? == "rf-rootrf-styled" {
            return Ok(message.siblings()?.pop());
        }
        Ok(None)
    });
    let mut added = false;
    ClientSendMessageEvents::MODIFY_CHAT.register(move |text| {
        assert_ne!(text, "deny ✓🦀", "vetoed chat reached the modifier");
        if text == "rf-stage" {
            if !added {
                added = true;
                ClientSendMessageEvents::MODIFY_CHAT
                    .register(|text| Ok((text == "rf-end").then(|| "rf-late".into())));
            }
            return Ok(Some("rf\0🦀".into()));
        }
        Ok((text == "rf-equal").then(|| text.into()))
    });
    ClientSendMessageEvents::MODIFY_CHAT.register_utf16(|units| {
        if units.iter().copied().eq("rf\0🦀".encode_utf16()) {
            return Ok(Some("rf-middle".encode_utf16().collect()));
        }
        Ok((units == [0xdc01]).then(|| vec![0xd800, 0]))
    });
    ClientSendMessageEvents::MODIFY_CHAT.register_local(|text| {
        assert!(!text.contains('\u{fffd}'), "lossy modifier input");
        Ok((text == "rf-middle").then(|| "rf-end".into()))
    });
    ClientSendMessageEvents::ALLOW_COMMAND.register(|text| Ok(text != "rf-deny"));
    ClientSendMessageEvents::MODIFY_COMMAND.register(|text| {
        assert_ne!(text, "rf-deny", "vetoed command reached the modifier");
        Ok((text == "rf-change").then(|| "rf-replaced".into()))
    });
    ClientSendMessageEvents::MODIFY_COMMAND.register_utf16(|units| {
        Ok(units
            .iter()
            .copied()
            .eq("rf-replaced".encode_utf16())
            .then(|| "rf-final".encode_utf16().collect()))
    });
    ClientSendMessageEvents::CHAT_CANCELED.register(|text| {
        if text == "deny ✓🦀" {
            mark(CHAT_CANCELED);
        }
        Ok(())
    });
    ClientSendMessageEvents::COMMAND_CANCELED.register(|text| {
        if text == "rf-deny" {
            mark(COMMAND_CANCELED);
        }
        Ok(())
    });
}

pub fn client() {
    super::rendering::install();
    message_modifiers();
    ClientCommandRegistrationCallback::EVENT.register(|dispatcher, context| {
        dispatcher.with_java(|_, _| Ok(()))?;
        assert!(!context.enabled_features()?.is_empty()?);
        mark(COMMANDS);
        Ok(())
    });
    ClientLevelEvents::AFTER_CLIENT_LEVEL_CHANGE.register(|_client, level| {
        assert!(level.is_client_side()?);
        mark(CLIENT_LEVEL);
        Ok(())
    });
    ClientChunkEvents::CHUNK_LOAD.register(|level, chunk| {
        if first(CLIENT_CHUNK) {
            assert!(level.is_client_side()?);
            let pos = chunk.pos()?;
            assert_eq!(pos.max_block_z()? - pos.min_block_z()?, 15);
        }
        Ok(())
    });
    ClientTickEvents::END_LEVEL_TICK.register(|level| {
        if first(CLIENT_TICK) {
            assert!(level.is_client_side()?);
            assert!(level.entity_count()? >= 0);
        }
        Ok(())
    });
    ClientPlayConnectionEvents::JOIN.register_local(|handler, _sender, client| {
        crate::protocol::check_peer(handler)?;
        assert!(client.has_singleplayer_server()?);
        mark(CLIENT_JOIN);
        Ok(())
    });
    ScreenEvents::AFTER_INIT.register(|_client, screen, width, height| {
        assert_eq!((screen.width()?, screen.height()?), (width, height));
        mark(SCREEN);
        Ok(())
    });
    // STOP_ON_FALSE suppresses the second listener for the denied message.
    ClientSendMessageEvents::ALLOW_CHAT.register(|message| Ok(message != "deny ✓🦀"));
    ClientSendMessageEvents::ALLOW_CHAT.register(|message| {
        assert_ne!(message, "deny ✓🦀");
        if message == "allow ✓🦀" {
            mark(ALLOW);
        }
        Ok(true)
    });
    // ALL_TRUE calls both listeners, even if the first one returns false.
    ClientReceiveMessageEvents::ALLOW_GAME
        .register(|text, overlay| Ok(!overlay || text.string()? != "vote"));
    ClientReceiveMessageEvents::ALLOW_GAME.register(|text, overlay| {
        if overlay && text.string()? == "vote" {
            mark(ALL_VOTES);
        }
        Ok(true)
    });
    // Both nullable arguments are absent for anonymous chat. A profile
    // without a signed message is another valid shape.
    ClientReceiveMessageEvents::ALLOW_CHAT
        .register(|message, _, _, _, _| Ok(message.string()? != "anonymous projection"));
    ClientReceiveMessageEvents::ALLOW_CHAT.register_local(|message, signed, sender, _, time| {
        match message.string()?.as_str() {
            "anonymous projection" => {
                assert!(signed.is_none() && sender.is_none());
                assert!(time.with_java(|java, raw| {
                    java.env.is_instance_of(
                        raw,
                        fabric::__private::jni::jni_str!(
                            jni = ::fabric::__private::jni,
                            "java/time/Instant"
                        ),
                    )
                })?);
                mark(ANONYMOUS);
            }
            "sender projection" => {
                assert!(signed.is_none());
                let profile = sender.expect("missing profile");
                assert!(profile.with_java(|java, raw| {
                    java.env.is_instance_of(
                        raw,
                        fabric::__private::jni::jni_str!(
                            jni = ::fabric::__private::jni,
                            "com/mojang/authlib/GameProfile"
                        ),
                    )
                })?);
                mark(PROFILE);
            }
            _ => {}
        }
        Ok(true)
    });
    ServerboundPlayChannelEvents::REGISTER.register_local(|_, _, _, channels| {
        // Real channel updates can also arrive off-owner. The explicit
        // invocation on the client thread must provide a live list.
        if channels
            .with_java(|java, raw| {
                java.env.is_instance_of(
                    raw,
                    fabric::__private::jni::jni_str!(
                        jni = ::fabric::__private::jni,
                        "java/util/List"
                    ),
                )
            })
            .is_ok_and(|list| list)
        {
            mark(CHANNELS);
        }
        Ok(())
    });
    // Exercise two separate projected object slots on Rayon and a nullable
    // argument through a real Fabric callback.
    for _ in 0..2 {
        PlayerBlockBreakEvents::AFTER.register(|level, _, pos, state, block| {
            assert!(block.is_none());
            assert_eq!(level.block_state(pos)?.is_air()?, state.is_air()?);
            Ok(())
        });
    }
    ClientHotbarScrollEvents::AFTER.register(|inventory, before, after, dx, dy| {
        assert_eq!((before, after, dx, dy), (3, 5, -0.5, 1.25));
        assert!(inventory.size()? > 5);
        mark(SCROLL);
        Ok(())
    });
}
