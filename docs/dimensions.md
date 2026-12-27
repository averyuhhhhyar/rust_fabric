# Flat dimensions

Declare a dimension during common initialization. Use a stable ID in your
mod's namespace and keep its data pack installed while the world uses it.

```rust
use fabric::content::{DimensionKey, RegistrationError, flat_dimension};

fn quarry() -> Result<DimensionKey<'static>, RegistrationError> {
    flat_dimension!(
        "amber:quarry",
        biome = "minecraft:plains",
        layers = [
            (1, "minecraft:bedrock"),
            (14, "minecraft:stone"),
            (1, "minecraft:moss_block"),
        ],
    )
}
```

The declaration adds `data/amber/dimension/quarry.json` to the JAR. Minecraft
resolves the biome and block IDs when loading world data. This generator
uses the Overworld dimension type. Layers start at its minimum Y and appear
in declaration order. Each height is positive and the total must fit within
384 blocks. The example fills 16 vertical blocks. Structure overrides are
empty and lakes are off. To request biome decoration, add
`features = true` to the declaration.

Use a fresh test world to check a new dimension. Changing the declaration
does not migrate existing chunks. Back up a saved world before changing its
dimension IDs, generation settings or installed packs.

## Run a command in another level

Accept a `DimensionKey` from the declaration, or use
`DimensionKey::parse("minecraft:the_nether")` for an existing level.
The key owns no game handle. The command borrows the target world only
for the closure and retains the actor, permissions and absolute position.

```rust
use fabric::content::DimensionKey;
use fabric::server::commands::Context;

fn inspect(source: &mut Context, key: DimensionKey<'_>) -> fabric::Result<Option<String>> {
    key.with_level(source, |there| there.dimension())
}
```

An unavailable dimension returns `Ok(None)` and skips the closure.
If a command writes blocks, check the caller's permission, the actual
target dimension and its bounds before editing. Reacquire the world on
each command. The helper does not create a portal or move the player.

The [lifecycle fixture](../tests/fixtures/lifecycle/src/data.rs) uses a
registered block for the top layer. Its
[dimension checks](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/DimensionChecks.java)
verify the biome and vertical order, place a marker in the test dimension,
and check that it survives reopening while the original level stays intact.

## Generate an ore vein

Call the following function during common initialization. This example places
veins in plains biomes, including a flat dimension if it selects this biome
and enables `features = true`. The dimension example above has features
disabled by default.

```rust
use fabric::content::{RegistrationError, mob::Biomes, ore};

fn amethyst() -> Result<(), RegistrationError> {
    ore!(
        "amber:amethyst_vein",
        block = "minecraft:amethyst_block",
        replaces = "#minecraft:stone_ore_replaceables",
        size = 8,
        attempts = 3,
        height = -8..=24,
        discard_air = 0.5,
    )?.underground_ore(Biomes::Key("minecraft:plains"))
}
```

The macro generates a feature and a placed feature in the mod's data
pack. `size` controls the vein generator (1–64), `attempts` is a count
per chunk (1–4096) and `height` is an inclusive range of absolute Y
coordinates. The optional `discard_air` probability defaults to zero.
Minecraft may place fewer blocks if the host is scarce. For a single host
use `replaces = "minecraft:stone"`.

A registration targets the biome wherever it occurs. Choose a single
`Biomes::Key`, a `Biomes::Tag("amber:crystal_biomes")` without a leading
hash, or one of the built-in dimension biome groups. Register each placed
feature only once per mod. Omit `underground_ore` when another pack
handles placement. In that case a data-only mod needs no biome adapter.
New generation rules apply in newly generated terrain.

## Scatter blocks over a surface

Use `surface_scatter!` for a vanilla simple-block feature that samples
surface positions. A matching support block or tag and two air cells are
required. Minecraft also checks whether the placed block can survive. For
example, a flower needs suitable soil. Pick a block designed for ordinary
world generation. A custom block's own behavior may have further effects.

```rust
use fabric::content::{RegistrationError, mob::Biomes, surface_scatter};

fn flowers() -> Result<(), RegistrationError> {
    surface_scatter!(
        "amber:flowers",
        block = "minecraft:dandelion",
        on = "minecraft:grass_block",
        attempts = 6,
    )?.vegetation(Biomes::Key("minecraft:plains"))
}
```

Use `on = "#amber:soil"` to match a tag. Each of the 1–4096 attempts
per chunk samples one column using the world generation surface height.
A failed check skips that column. Choose biomes carefully because a biome
selector also matches other dimensions containing that biome. For a
dimension-specific decoration, target a biome unique to that dimension.

## Change climate and water tint

```rust
use fabric::content::{BiomePatch, RegistrationError, mob::Biomes};

fn marshes() -> Result<(), RegistrationError> {
    BiomePatch::new()
        .precipitation(true)
        .temperature(0.25)
        .downfall(0.8)
        .water_color([0x28, 0x78, 0x85])
        .register("amber:marsh_climate", Biomes::Tag("amber:wetlands"))
}
```

Call the builder from common initialization. Supply a unique ID under your
mod's namespace, distinct from your feature registrations. The replacement
runs against each selected biome during registry construction. Omitted
fields retain their values. An empty change, nonfinite temperature or
downfall outside 0–1 is an error. Water tint uses three RGB bytes. Snow or
rain still depends on local temperature. Other mods may apply later changes.

The selector applies to every dimension using that biome. Changing the
climate does not regenerate or rewrite existing terrain.

## Select biomes by feature or structure

Start with a biome group. The following change tints the grass only in
plains where the plains village structure accepts that biome.

```rust
use fabric::content::{BiomePatch, BiomeSelector, EntryKey, RegistrationError, mob::Biomes};

fn village_grass() -> Result<(), RegistrationError> {
    let village = EntryKey::parse("minecraft:village_plains")?;
    let plains = BiomeSelector::new(Biomes::Key("minecraft:plains"))
        .valid_for_structure(village);
    BiomePatch::new()
        .grass_color([0x44, 0xab, 0x38])
        .register("amber:village_grass", plains)
}
```

Use `has_placement(PlacedFeatureKey::parse("minecraft:void_start_platform")?)`
for an existing placed feature. Combining both filters requires both
conditions. Repeating one filter replaces only that filter. Fabric checks
the biome selection context when constructing its registry. The predicate
does not load chunks, search for villages or depend on the results of
another modification. Grass and foliage tints are biome overrides. The
game still applies any local grass color modifier and biome blending.

## Set a biome's local spawn cost

Use a typed `MobKey` or an entity registry key. Here a rabbit contributes a
charge of 0.25 to the spawn potential. Minecraft compares the local cost to
the energy budget of 2.5 before spawning another rabbit.

```rust
use fabric::content::{BiomeSpawns, EntryKey, RegistrationError, mob::Biomes};

fn rabbit_cost() -> Result<(), RegistrationError> {
    let cost = BiomeSpawns::Charge {
        entity: EntryKey::parse("minecraft:rabbit")?,
        charge: 0.25,
        energy_budget: 2.5,
    };
    cost.register("amber:rabbit_cost", Biomes::Key("minecraft:meadow"))
}
```

Register each change once during common initialization under its own ID.
Use `BiomeSpawns::ClearCharge(entity)` to remove a charge. Both operations
leave spawn weights unchanged. An absent entity leaves the biome untouched.
A custom mob key converts with `mob.into()`.

`BiomeSpawns::CreatureProbability(0.1)` sets the probability of another
creature group during chunk generation. Use Minecraft’s range of
`0..=0.9999999`. High probabilities may request
many groups per chunk. Spawn costs and budgets must be finite and
nonnegative. These settings apply wherever a selected biome occurs.
