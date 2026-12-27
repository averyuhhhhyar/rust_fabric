# Registering content behavior

Declare keys in the common initializer. Registrations resolve after the initializer
has declared its blocks and items. Use your namespace for blocks, items, tags, game events and loot
tables. The target profession for a gift can belong to another mod. Write the blockstate and model files yourself or use the `block!` macro
at each declaration.

```rust
use fabric::content::{
    Block, BlockKey, ItemKey, RegistrationError,
    tables::{CopperAge, LandPath},
};

fn register() -> Result<(), RegistrationError> {
    let bright = BlockKey::parse("amber:bright")?
        .register(Block::new().weathering(CopperAge::Unaffected))?;
    let dull = BlockKey::parse("amber:dull")?
        .register(Block::new().weathering(CopperAge::Exposed))?;
    let sealed = BlockKey::parse("amber:sealed")?.register(Block::new())?;
    bright.oxidizes_to(dull)?.waxable_as(sealed)?;

    let brush = BlockKey::parse("amber:brush")?.register(Block::new())?;
    brush.flammable(5, 20)?
        .land_path(Some(LandPath::Sticky), None)?;
    ItemKey::parse("amber:seed")?.villager_compostable()?;
    Ok(())
}
```

Register `amber:seed` as an item in the same mod. The farmer table determines
what villagers put into a composter. Set the composting chance separately in
your data pack.

- `weathering` constructs a vanilla weathering copper block. The age controls
  the effect of nearby copper. Use a separate ordinary block for each waxed
  variant. A weathering block cannot also use a block entity, switch or use
  handler.
- `oxidizes_to` registers the next stage and reverse axe scrape. The last
  stage stops ticking. A stage can have only one predecessor and one successor.
  `waxable_as` registers honeycomb waxing and reverse scraping. Cycles,
  duplicate transitions and chains through waxed variants are errors.
- `flammable` takes the ignite and burn odds, in that order. Vanilla oak
  planks use 5 and 20. These numbers are weights in the fire simulation.
- `land_path` sets the path type of the block and the effect on neighboring
  paths. Use `None` in one position for vanilla behavior there.

## Fire odds by block tag

```rust
use fabric::content::{RegistrationError, tags::{TagKey, registry}};

fn register_fire() -> Result<(), RegistrationError> {
    TagKey::<registry::Block>::parse("amber:kindling")?.flammable(7, 33)
}
```

Declare `amber:kindling` in `resources/data/amber/tags/block/kindling.json`.
Fabric resolves membership on each data pack reload. Direct block settings
take precedence. Avoid conflicting odds on overlapping tags. A missing tag
has no members.

## Separate fire blocks

```rust
use fabric::content::{Block, BlockKey, RegistrationError, tags::{TagKey, registry}};

fn register_flame() -> Result<(), RegistrationError> {
    let flame = BlockKey::parse("amber:flame")?.register_fire(Block::new().light(9))?;
    let tag = TagKey::<registry::Block>::parse("amber:kindling")?;
    flame.set_tag(&tag, 12, 42)?;
    flame.set_block(BlockKey::parse("amber:sealed")?, 0, 0)?;
    Ok(())
}
```

This constructs Minecraft's `FireBlock` with its own Fabric table. Supply
the fire's blockstate and model assets. The block is replaceable,
collisionless and drops no loot. Its own table starts without the burn
odds that vanilla sets up for `minecraft:fire`. Both the fire and its block
or tag targets must belong to your mod. A block override of zero for both
odds disables burning even when that block belongs to a flammable tag.
This registration leaves the vanilla ignition item and fire spread rules
unchanged. A fire block cannot also have a block entity, use callback,
switch or weathering.

## Hero of the Village gifts

To replace a profession's gift, use the profession's existing ID and a loot
table in your own namespace.

```rust
use fabric::content::{LootTableKey, RegistrationError, VillagerProfessionKey};

fn register_gift() -> Result<(), RegistrationError> {
    let seeds = LootTableKey::parse("amber:gifts/seeds")?;
    VillagerProfessionKey::parse("minecraft:farmer")?.hero_gift(seeds)?;
    Ok(())
}
```

Supply `resources/data/amber/loot_table/gifts/seeds.json` with loot context
`minecraft:gift`. The active data pack supplies the contents, including after
a reload. Register once per profession in each mod. Fabric keeps the last
registration if multiple mods target the same profession.

## Creative tabs

Use an existing tab key to add one item with `Item::creative_tab`, or create
your own tab. This example assumes that `amber:seed` and `amber:fruit` are
registered and that your language file defines `itemGroup.amber.garden`.

```rust
use fabric::content::{CreativeTab, ItemKey, RegistrationError, TabPlacement, TabVisibility};

fn tabs() -> Result<(), RegistrationError> {
    let seed = ItemKey::parse("amber:seed")?;
    let fruit = ItemKey::parse("amber:fruit")?;
    CreativeTab::parse("amber:garden")?
        .register("itemGroup.amber.garden", seed)?
        .append(&[seed, fruit])?;
    let diamond = ItemKey::parse("minecraft:diamond")?;
    CreativeTab::INGREDIENTS.modify(
        TabPlacement::Before(diamond), TabVisibility::Both, &[seed, fruit],
    )?;
    Ok(())
}
```

Explicit edits follow this mod's per-item additions. Supply a nonempty,
ordered set of distinct items. Use `TabOnly` or `SearchOnly` to restrict
visibility. A registered anchor missing from a list causes the edited items
to append to that list. The game resolves item stacks again on every rebuild.

Use `cargo fabric --offline api BlockKey::oxidizes_to` or
`cargo fabric --offline api CreativeTab::modify` for exact signatures.

## Custom game events

`GameEventKey` names an in-world signal. Register it from common initialization,
then emit it from a synchronous callback with a live server level.

```rust
use fabric::content::{GameEventKey, RegistrationError};

fn ring() -> Result<GameEventKey<'static>, RegistrationError> {
    GameEventKey::parse("amber:ring")?.register(16, Some(9))
}
```

The first argument sets the notification radius in blocks (1–255). Supply
`None` to skip the frequency mapping or `Some(1)` through `Some(15)` for a
comparator signal. To opt into sculk sensor detection, append the ID in
`resources/data/minecraft/tags/game_event/vibrations.json`.

```json
{"replace": false, "values": ["amber:ring"]}
```

From the callback, `key.emit(level, position)?` uses a
`fabric::server::blocks::BlockPos` and emits without a source entity.
A successful dispatch does not guarantee detection. Tags, distance,
occlusion and sensor cooldown still apply. An unregistered key or an origin
outside the world or its loaded chunks returns `false`. The bridge rejects
client and off-thread calls. Emitting an existing vanilla or modded event
requires only its parsed key.

## Dynamic land paths

Use `BlockKey::dynamic_land_path` when traversal depends on block state or
location. For a powered hazard, register a classifier during common init.

```rust
use fabric::content::{BlockKey, RegistrationError, tables::LandPath};

fn register_path() -> Result<(), RegistrationError> {
    BlockKey::parse("amber:heater")?.dynamic_land_path(|q| {
        match (q.light_emission, q.neighbor) {
            (0, _) => None,
            (_, false) => Some(LandPath::Fire),
            (_, true) => Some(LandPath::FireInNeighbor),
        }
    })?;
    Ok(())
}
```

Each Fabric query enters Rust synchronously once with the position, level
minimum Y and height, state emission (0–15) and neighbor flag. Return
`None` to retain the game's classification. This function can run on a
pathfinding thread. Use the values supplied, avoid blocking and keep world
access on the game thread. A block may have one static or dynamic path
declaration in this mod.
