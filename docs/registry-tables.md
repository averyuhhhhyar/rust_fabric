# Registering content behavior

Declare keys in the common initializer. Registrations resolve after the initializer
has declared its blocks and items. The keys in these tables must belong to your
mod. Write the blockstate and model files yourself or use the `block!` macro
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
