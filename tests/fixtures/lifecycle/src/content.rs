//! No Java source in the mod. The GameTest observes the installed items.
use fabric::content::mob::{
    Biomes, Cuboid, GroundSpawn, MobCategory, MobData, MobKey, MobType, Renderer, Surface,
};
use fabric::{
    content::{Block, BlockSound, CreativeTab, Item, ItemKey, Rarity, RegistrationError},
    minecraft::{
        InteractionHand, InteractionResult, ItemId, Level, Player, Registry, cached_items,
    },
};

use fabric::content::fluid::{BUCKET, FluidKey, FluidPort, FluidTank, Transfer};
use fabric::content::lookup::{BlockLookup, EntityLookup};
use fabric::minecraft::Direction;
use fabric::server::blocks::BlockPos;

mod food;

const POWER: &str = "rustfabric_lifecycle:power";
const EXTERNAL: &str = "rustfabric_events_test:power";

use fabric::content::mob::{Attribute, Controls, Goal, GoalAction, GoalEvent, Modifier, Operation};

const BONUS: &[Modifier] = &[Modifier::new(
    "rustfabric_lifecycle:guard",
    6.0,
    Operation::AddValue,
)];
const STATS: &[Attribute] = &[
    Attribute::existing("minecraft:max_health", 32.0).modifiers(BONUS),
    Attribute::ranged("rustfabric_lifecycle:alertness", 7.0, 0.0, 10.0, true),
];

// Two goals compete for LOOK. The second would start prematurely were the
// first goal's flag ignored. Record invalid transitions as a sticky error.
const GOALS: &[Goal] = &[
    Goal::nearest(0, "rustfabric_lifecycle:glider", true),
    Goal::custom(
        1,
        Controls::LOOK,
        |_, mob| mob.target_id.is_some() && (0..2).contains(&mob.data),
        |stage, mob| {
            let next = match (stage, mob.data) {
                (GoalEvent::Start, 0) => 1,
                (GoalEvent::Tick, 1 | 2) => 2,
                (GoalEvent::Stop, 2) => 3,
                _ => -1,
            };
            GoalAction::NONE.set_data(next).face_target()
        },
    ),
    Goal::custom(
        2,
        Controls::LOOK,
        |_, mob| mob.target_id.is_some() && (0..5).contains(&mob.data),
        |stage, mob| {
            let next = match (stage, mob.data) {
                (GoalEvent::Start, 3) => 4,
                (GoalEvent::Tick, 4 | 5) => 5,
                (GoalEvent::Stop, 5) => 6,
                _ => -1,
            };
            GoalAction::NONE.set_data(next)
        },
    ),
];

const GLIDER_LAYERS: &[fabric::content::mob::ModelLayer] =
    &[fabric::content::mob::ModelLayer::new(
        "minecraft:textures/entity/slime/magmacube.png",
        &[Cuboid::new([-6, 14, -6], [12, 2, 12], [0, 0])],
    )
    .when_bits(2)];
const GLIDER_BODY: &[Cuboid] = &[Cuboid::new([-4, 0, -4], [8, 14, 8], [0, 0])];
use fabric::content::{MenuKey, MenuPayload, MenuSlot, SimpleMenu};

const TRAY: &str = "rustfabric_lifecycle:tray";

fn use_menu(
    player: &Player<'_, '_>,
    level: &Level<'_, '_>,
    hand: InteractionHand,
) -> fabric::Result<InteractionResult> {
    let key = MenuKey::parse(TRAY).expect("fixed menu identifier");
    if hand == InteractionHand::MainHand {
        if level.is_client_side()? {
            return Ok(InteractionResult::Success);
        }
        return Ok(if key.open(player, MenuPayload(i32::MIN))? {
            InteractionResult::SuccessServer
        } else {
            InteractionResult::Fail
        });
    }
    let first = MenuSlot::at(0, 0).unwrap();
    let past_end = MenuSlot::at(2, 0).unwrap();
    let payload = key.payload(player)?;
    let slot = key.slot(player, first)?;
    Ok(match (payload, slot) {
        (None, None) => InteractionResult::Pass,
        (Some(MenuPayload(i32::MIN)), Some(stack)) if key.slot(player, past_end)?.is_none() => {
            if stack.is_empty() {
                InteractionResult::Success
            } else if stack.count() == 7 {
                InteractionResult::Consume
            } else {
                InteractionResult::Fail
            }
        }
        _ => InteractionResult::Fail,
    })
}

fn use_tank(level: &Level<'_, '_>, at: BlockPos) -> fabric::Result<InteractionResult> {
    let port = FluidPort::new(at, Some(Direction::Up));
    let water = FluidKey::parse("minecraft:water").unwrap();
    let full = FluidPort::new(at, None);
    if FluidPort::new(at, Some(Direction::Down))
        .snapshot(level)?
        .is_some()
        || port.insert(level, water, BUCKET + 1, Transfer::Exact)? != Some(0)
        || port.insert(level, water, BUCKET + 1, Transfer::Simulate)? != Some(BUCKET)
    {
        return Ok(InteractionResult::Fail);
    }
    let Some(empty) = full.snapshot(level)? else {
        return Ok(InteractionResult::Fail);
    };
    if !matches!(empty.as_slice(), [view] if view.fluid.is_none() && view.amount == 0 && view.capacity == BUCKET)
        || port.insert(level, water, BUCKET + 1, Transfer::UpTo)? != Some(BUCKET)
        || port.extract(level, water, BUCKET + 1, Transfer::Exact)? != Some(0)
        || port.extract(level, water, 1, Transfer::Exact)? != Some(1)
    {
        return Ok(InteractionResult::Fail);
    }
    let Some(filled) = full.snapshot(level)? else {
        return Ok(InteractionResult::Fail);
    };
    if !matches!(filled.as_slice(), [view] if view.fluid.as_deref() == Some(water.as_str()) && !view.has_components && view.amount == BUCKET - 1)
    {
        return Ok(InteractionResult::Fail);
    }
    Ok(InteractionResult::SuccessServer)
}

const NECTAR: &str = "rustfabric_lifecycle:nectar";

fn hand_transfer(
    player: &Player<'_, '_>,
    at: BlockPos,
    stage: i32,
) -> fabric::Result<InteractionResult> {
    let source = FluidPort::new(at, None);
    let water = FluidKey::parse("minecraft:water").unwrap();
    let hand = InteractionHand::OffHand;
    let nectar = FluidKey::parse(NECTAR).unwrap();
    let ok = match stage {
        27 => {
            source.fill_hand(player, hand, water, BUCKET, Transfer::Exact)? == Some(0)
                && source.fill_hand(player, hand, water, BUCKET, Transfer::Simulate)?
                    == Some(BUCKET / 3)
                && source.fill_hand(player, hand, water, BUCKET / 3, Transfer::Exact)?
                    == Some(BUCKET / 3)
        }
        28 => source
            .drain_hand(player, hand, water, BUCKET, Transfer::UpTo)
            .is_err(),
        29 => {
            source.drain_hand(player, hand, water, BUCKET / 3, Transfer::Exact)? == Some(BUCKET / 3)
        }
        31 => {
            source.drain_hand(player, hand, water, BUCKET, Transfer::Exact)? == Some(0)
                && source.drain_hand(player, hand, nectar, BUCKET + 1, Transfer::Exact)? == Some(0)
                && source.drain_hand(player, hand, nectar, BUCKET, Transfer::Simulate)?
                    == Some(BUCKET)
                && source.drain_hand(player, hand, nectar, BUCKET, Transfer::Exact)? == Some(BUCKET)
        }
        32 => {
            source.fill_hand(player, hand, nectar, BUCKET - 1, Transfer::Exact)? == Some(0)
                && source.fill_hand(player, hand, nectar, BUCKET, Transfer::Simulate)?
                    == Some(BUCKET)
                && source.fill_hand(player, hand, nectar, BUCKET, Transfer::Exact)? == Some(BUCKET)
        }
        _ => false,
    };
    Ok(if ok {
        InteractionResult::SuccessServer
    } else {
        InteractionResult::Fail
    })
}

const CHARGE: &str = "rustfabric_lifecycle:charge";

fn charge(level: &Level<'_, '_>, at: BlockPos) -> fabric::Result<InteractionResult> {
    use fabric::content::resource::{ResourceKey, ResourcePort};
    let key = ResourceKey::parse(CHARGE).unwrap();
    let source = ResourcePort::new(key, at, Some(Direction::North));
    let dest = ResourcePort::new(key, BlockPos::new(at.x + 1, at.y, at.z), None);
    let west = ResourcePort::new(key, at, Some(Direction::West));
    let other = ResourcePort::new(
        ResourceKey::parse("rustfabric_lifecycle:other").unwrap(),
        dest.position,
        None,
    );
    if west.snapshot(level)?.is_some()
        || source.insert(level, 121, Transfer::Simulate)? != Some(120)
        || source.insert(level, 121, Transfer::Exact)? != Some(0)
        || source.insert(level, 80, Transfer::Exact)? != Some(80)
        || source.extract(level, 81, Transfer::Exact)? != Some(0)
        || source.extract(level, 3, Transfer::Exact)? != Some(3)
        || source.move_to(level, other, 5, Transfer::Exact).is_ok()
        || source.move_to(level, dest, 78, Transfer::Exact)? != Some(0)
        || source.move_to(level, dest, 7, Transfer::Exact)? != Some(7)
    {
        return Ok(InteractionResult::Fail);
    }
    let Some(views) = source.snapshot(level)? else {
        return Ok(InteractionResult::Fail);
    };
    Ok(
        if views.len() == 1
            && views[0].resource.as_deref() == Some(CHARGE)
            && views[0].amount == 70
            && views[0].capacity == 120
        {
            InteractionResult::SuccessServer
        } else {
            InteractionResult::Fail
        },
    )
}

fn transfer(level: &Level<'_, '_>, at: BlockPos) -> fabric::Result<InteractionResult> {
    use fabric::content::inventory::InventoryPort;
    let north = InventoryPort::new(BlockPos::new(at.x, at.y, at.z - 1), Some(Direction::Up));
    let south = InventoryPort::new(BlockPos::new(at.x, at.y, at.z + 1), None);
    let gem = ItemKey::parse(GEM).unwrap();
    let Some(views) = north.snapshot(level)? else {
        return Ok(InteractionResult::Fail);
    };
    if !views
        .iter()
        .any(|v| v.item.as_deref() == Some(GEM) && v.has_components && v.amount == 1)
        || north.insert(level, gem, 4, Transfer::Exact)? != Some(4)
        || north.extract(level, gem, 5, Transfer::Exact)? != Some(0)
        || north.extract(level, gem, 1, Transfer::Exact)? != Some(1)
        || north.move_to(level, north, gem, 1, Transfer::Exact).is_ok()
        || north.move_to(level, south, gem, 3, Transfer::Exact)? != Some(0)
        || north.move_to(level, south, gem, 3, Transfer::Simulate)? != Some(1)
        || north.move_to(level, south, gem, 3, Transfer::UpTo)? != Some(1)
    {
        return Ok(InteractionResult::Fail);
    }

    let store = InventoryPort::new(at, Some(Direction::Down));
    let Some(stored) = store.snapshot(level)? else {
        return Ok(InteractionResult::Fail);
    };
    if stored.len() != 2
        || stored.iter().any(|v| v.amount != 0 || v.item.is_some())
        || store.insert(level, gem, 11, Transfer::Exact)? != Some(0)
        || store.insert(level, gem, 11, Transfer::UpTo)? != Some(10)
        || store.extract(level, gem, 10, Transfer::Exact)? != Some(10)
    {
        return Ok(InteractionResult::Fail);
    }
    let water = FluidKey::parse("minecraft:water").unwrap();
    let first = FluidPort::new(at, None);
    let east = FluidPort::new(BlockPos::new(at.x + 1, at.y, at.z), Some(Direction::Up));
    if first.move_to(level, east, water, BUCKET, Transfer::Exact)? != Some(0)
        || first.move_to(level, east, water, BUCKET, Transfer::Simulate)? != Some(BUCKET - 1)
        || first.move_to(level, east, water, BUCKET, Transfer::UpTo)? != Some(BUCKET - 1)
        || east.move_to(level, first, water, BUCKET - 1, Transfer::Exact)? != Some(BUCKET - 1)
    {
        return Ok(InteractionResult::Fail);
    }
    Ok(InteractionResult::SuccessServer)
}

const GEM: &str = "rustfabric_lifecycle:gem";

fn use_gem(
    player: &Player<'_, '_>,
    level: &Level<'_, '_>,
    hand: InteractionHand,
) -> fabric::Result<InteractionResult> {
    if hand != InteractionHand::MainHand || player.is_spectator()? {
        return Ok(InteractionResult::Fail);
    }
    Ok(if level.is_client_side()? {
        InteractionResult::Success
    } else {
        InteractionResult::SuccessServer
    })
}

// Only the logical server transfers the item. The split returns a fresh
// Java stack. Adding it back consumes one part and changes the old alias.
fn use_tool(
    player: &Player<'_, '_>,
    level: &Level<'_, '_>,
    hand: InteractionHand,
) -> fabric::Result<InteractionResult> {
    if hand == InteractionHand::OffHand && !level.is_client_side()? {
        let inventory = player.inventory()?;
        let source = inventory.stack(1)?;
        let slot = inventory.free_slot()?;
        let before = source.count()?;
        if before > 2 && slot >= 0 {
            let moved = source.split(2)?;
            assert_eq!(source.count()?, before - 2);
            let single = moved.split(1)?;
            assert_eq!(moved.count()?, 1);
            assert!(player.add_item(&single)?);
            assert!(single.is_empty()?);
            assert_eq!(source.count()?, before - 1);
            inventory.set_item(slot, &moved)?;
        }
    }
    Ok(InteractionResult::Consume)
}

pub(super) fn register() -> Result<(), RegistrationError> {
    let nectar = FluidKey::parse(NECTAR)?;
    let liquid = fabric::content::fluid::FluidType::new(
        "minecraft:block/water_still",
        "minecraft:block/water_flow",
    )?
    .flow(10, 2, 3)
    .light(4)
    .tint(0xffffaa33);
    assert_eq!(nectar.register(liquid)?, nectar);
    assert_eq!(nectar.register(liquid), Err(RegistrationError::Duplicate));
    assert!(cached_items().is_none());
    // A dead expression must not leave resource data in the linked library.
    if false {
        fabric::content::block!(
            "rustfabric_lifecycle:unreachable_block",
            model = "minecraft:block/coal_block",
        )?
        .register(Block::new())?;
        fabric::content::item!(
            "rustfabric_lifecycle:unreachable",
            model = "minecraft:item/coal"
        )?
        .register(Item::new)?;
    }
    fabric::content::BlockKey::parse("rustfabric_lifecycle:dial")?
        .register(
            Block::new()
                .strength(2.0, 5.0)
                .light(13)
                .switchable(|state| (state.facing != Direction::South).then_some(!state.lit)),
        )?
        .register_item(Item::new)?;
    let brick = fabric::content::block!(
        "rustfabric_lifecycle:beacon_brick",
        texture = "minecraft:block/gold_block",
        mineable = Pickaxe(Iron),
        drop = "rustfabric_lifecycle:gem",
        drop_count = 2,
        silk_touch = true,
        item = true,
        en_us = "Beacon Brick",
        fr_fr = "Brique phare",
    )?
    .register(
        Block::new()
            .strength(3.0, 7.0)
            .light(12)
            .block_entity(
                fabric::content::BlockEntity::new(-1)
                    .publish_render_data()
                    .item_store(
                        fabric::content::inventory::ItemStore::new(2, 5)
                            .unwrap()
                            .sides(&[Direction::Down])
                            .unwrap(),
                    )
                    .resource_tank(
                        fabric::content::resource::ResourceTank::new(
                            fabric::content::resource::ResourceKey::parse(CHARGE)?,
                            120,
                        )
                        .unwrap()
                        .sides(&[Direction::North])
                        .unwrap(),
                    )
                    .fluid_tank(
                        FluidTank::new(BUCKET)
                            .unwrap()
                            .sides(&[Direction::Up])
                            .unwrap(),
                    )
                    .server_tick(|tick| tick.data.wrapping_add(1)),
            )
            .on_use(|player, level, position| {
                if player.is_spectator()? || level.block_state(position)?.is_air()? {
                    return Ok(InteractionResult::Pass);
                }
                let at = BlockPos::new(position.x()?, position.y()?, position.z()?);
                use fabric::content::lookup::{biome_id, render_data};
                let outside = BlockPos::new(at.x, i32::MAX, at.z);
                if render_data(level, at)?.is_none()
                    || !biome_id(level, at)?.is_some_and(|id| id.contains(':'))
                    || render_data(level, outside)?.is_some()
                    || biome_id(level, outside)?.is_some()
                {
                    return Ok(InteractionResult::Fail);
                }
                let local = BlockLookup::parse(POWER).unwrap();
                if local.find(level, at, Some(Direction::Up))? != Some(at.y)
                    || local.find(level, at, Some(Direction::Down))?.is_some()
                {
                    return Ok(InteractionResult::Fail);
                }
                let external = BlockLookup::parse(EXTERNAL)
                    .unwrap()
                    .find(level, at, None)?;
                if let Some(signal) = external {
                    if matches!(signal, 27..=29 | 31 | 32) {
                        return hand_transfer(player, at, signal);
                    }
                    if signal == 30 {
                        return charge(level, at);
                    }
                    if signal == 26 {
                        return transfer(level, at);
                    }
                    if signal == i32::MAX {
                        return use_tank(level, at);
                    }
                    return Ok(if signal == i32::MIN {
                        InteractionResult::Consume
                    } else {
                        InteractionResult::Fail
                    });
                }
                let health = player.health()?;
                let max = player.max_health()?;
                if health >= max {
                    return Ok(InteractionResult::Fail);
                }
                player.set_health((health + 1.0).min(max))?;
                Ok(InteractionResult::SuccessServer)
            })
            .sound(BlockSound::Glass),
    )?;
    let backup = BlockLookup::parse("rustfabric_lifecycle:backup")?;
    backup.register_fallback_for(fabric::content::BlockKey::parse("minecraft:stone")?, |q| {
        (q.side == Some(Direction::Up)).then_some(q.position.y)
    })?;
    backup.register_fallback_for(fabric::content::BlockKey::parse("minecraft:dirt")?, |q| {
        q.side.is_none().then_some(i32::MIN)
    })?;
    EntityLookup::parse("rustfabric_lifecycle:backup")?.register_fallback_for(
        MobKey::parse("minecraft:player").expect("vanilla player key"),
        |q| (q.side == Some(Direction::North)).then_some(q.id),
    )?;
    BlockLookup::parse(POWER)?.register_for(brick, |request| match request.side {
        Some(Direction::Down) => None,
        None => Some(i32::MIN),
        _ => Some(request.position.y),
    })?;
    brick.register_item(|| Item::new().creative_tab(CreativeTab::BUILDING_BLOCKS))?;
    MobKey::parse("rustfabric_lifecycle:sentinel")
        .unwrap()
        .register(
            MobType::new(MobCategory::Creature, |_| MobData::new(0))
                .dimensions(0.5, 0.875)
                .persistent()
                .attributes(STATS)
                .goals(GOALS)
                .renderer(Renderer::new(
                    "minecraft:textures/entity/slime/magmacube.png",
                    [64, 32],
                    GLIDER_BODY,
                )),
        )
        .expect("register sentinel");
    let glider = fabric::content::mob!(
        "rustfabric_lifecycle:glider",
        en_us = "Glider",
        fr_fr = "Planeur"
    )
    .expect("valid glider identifier");
    glider
        .register(
            MobType::new(MobCategory::Creature, |spawn| {
                MobData::new(!spawn.entity_id())
            })
            .dimensions(0.5, 0.875)
            .tracking(8, 4)
            .persistent()
            .natural_spawn(
                GroundSpawn::new(Biomes::Key("minecraft:plains"), 7, 1, 3)
                    .height(-64, 255)
                    .on(Surface::Tag("minecraft:dirt"))
                    .predicate(|site| !site.chunk_generation && site.x % 2 == 0),
            )
            .renderer(
                Renderer::new(
                    "minecraft:textures/entity/slime/slime.png",
                    [64, 32],
                    GLIDER_BODY,
                )
                .layers(GLIDER_LAYERS)
                .bob(4, 20)
                .walk_sway(15)
                .shadow(0.25)
                .variant(1, "minecraft:textures/entity/slime/magmacube.png"),
            ),
        )
        .expect("register glider");
    let signal = EntityLookup::parse(POWER)?;
    signal.register_for(glider, |request| {
        (request.side == Some(Direction::North)).then_some(request.id)
    })?;
    let external = EntityLookup::parse(EXTERNAL)?;
    fabric::event::PlayerPickItemEvents::ENTITY.register_local(move |player, entity, include| {
        if !include
            && signal.find(entity, Some(Direction::North))?.is_some()
            && external.find(entity, Some(Direction::East))? == Some(i32::MAX)
        {
            return player.main_hand_item().map(Some);
        }
        Ok(None)
    });
    ItemKey::parse("rustfabric_lifecycle:glider_spawn_egg")?
        .register(|| Item::new().spawn_egg(glider))?;
    MenuKey::parse(TRAY)?.register(SimpleMenu::new(2, "Rust tray"))?;
    ItemKey::parse("rustfabric_lifecycle:plain")?.register(|| Item::new().on_use(use_menu))?;
    food::register()?;
    let gem = fabric::content::item!(
        "rustfabric_lifecycle:gem",
        texture = "minecraft:item/amethyst_shard",
        en_us = "Test Gem",
        fr_fr = "Gemme de test",
    )?
    .register(|| {
        Item::new()
            .stacks_to(16)
            .rarity(Rarity::Rare)
            .fire_resistant()
            .on_use(use_gem)
            .creative_tab(CreativeTab::INGREDIENTS)
    })?;
    let plain = ItemKey::parse("rustfabric_lifecycle:plain")?;
    let water = FluidKey::parse("minecraft:water")?;
    let large = fabric::content::fluid::ItemFluid::register(plain, gem, water, BUCKET)?;
    let small = fabric::content::fluid::ItemFluid::register(
        plain,
        ItemKey::parse("rustfabric_lifecycle:beacon_brick")?,
        water,
        BUCKET / 3,
    )?;
    let listeners = fabric::event::FluidStorage::GENERAL_COMBINED_PROVIDER;
    listeners.register(|_| {
        mark_provider(4);
        Ok(None)
    });
    let per_item = fabric::event::FluidStorage::COMBINED_ITEM_API_PROVIDER;
    assert_eq!(
        per_item.register(ItemKey::parse("minecraft:air")?, |_| Ok(None)),
        Err(RegistrationError::InvalidItemFluid)
    );
    assert!(cached_items().is_none());
    per_item.register(plain, |_| {
        mark_provider(1);
        Ok(None)
    })?;
    per_item.register(plain, move |input| {
        mark_provider(2);
        Ok((input.amount == 2).then_some(small))
    })?;
    per_item.register(plain, move |input| {
        mark_provider(3);
        Ok((input.amount == 2).then_some(large))
    })?;
    per_item.register(gem, |_| {
        mark_provider(5);
        Ok(None)
    })?;
    listeners.register(move |_context| Ok(Some(large)));
    listeners.register(move |_context| Ok(Some(small)));
    listeners.register(move |_context| Ok(Some(large)));
    assert_eq!(gem.register(Item::new), Err(RegistrationError::Duplicate));
    ItemKey::parse("rustfabric_lifecycle:tool")?.register(|| {
        Item::new()
            .durability(300)
            .creative_tab(CreativeTab::TOOLS_AND_UTILITIES)
            .on_use(use_tool)
    })?;
    assert!(cached_items().is_none());
    Ok(())
}

thread_local! {
    static PROVIDER_TRACE: std::cell::Cell<Option<i32>>=const{std::cell::Cell::new(None)};
}

#[fabric::java_export(class = "dev.tests.FluidProbe", abi = "panama")]
fn providers(on: bool) -> i32 {
    PROVIDER_TRACE.replace(on.then_some(0)).unwrap_or(0)
}

fn mark_provider(digit: i32) {
    if let Some(value) = PROVIDER_TRACE.get() {
        PROVIDER_TRACE.set(Some(value * 10 + digit));
    }
}

pub(super) fn check(items: &Registry<ItemId>) {
    assert_eq!(items.key(items.id(GEM).unwrap()), GEM);
    let late = ItemKey::parse("rustfabric_lifecycle:late").unwrap();
    assert_eq!(
        fabric::event::FluidStorage::COMBINED_ITEM_API_PROVIDER.register(late, |_| Ok(None)),
        Err(RegistrationError::OutsideInitializer)
    );
    assert_eq!(
        late.register(Item::new),
        Err(RegistrationError::OutsideInitializer)
    );
    assert!(items.id(late.as_str()).is_none());
}
