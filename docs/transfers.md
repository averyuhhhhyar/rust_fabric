# Lookups and transfers

Use a lookup to ask a block or an entity for an optional value. Use a port to
read a storage or transfer its contents. The examples use
`fabric::server::blocks::BlockPos`, the owned position with integer coordinates.

Register content in the common initializer. Read or mutate the world only in
an owner-thread callback. A worker proxy cannot make these calls. For a
parallel event, choose `register_local` when the listener needs the live world.
Keep a registry key or an owned snapshot across callbacks. Resolve the next
operation against the current world.

## Provide a value another mod can read

Here the mod ID is `amber`. Supply the block's assets in the mod resources.
This block returns its Y coordinate when queried from above and declines
other requests. An absent face is a distinct request that the callback can choose
to support.

```rust
use fabric::content::{Block, BlockKey, RegistrationError, lookup::BlockLookup};
use fabric::minecraft::Direction;

fn register_meter() -> Result<(), RegistrationError> {
    let meter = BlockKey::parse("amber:meter")?.register(Block::new())?;
    BlockLookup::parse("amber:height")?.register_for(meter, |request| {
        (request.side == Some(Direction::Up)).then_some(request.position.y)
    })
}
```

Register the provider after its target. Both the provider ID and the target
belong to your mod. To query a compatible provider from another mod, use its
published ID and the same face contract.

```rust
use fabric::content::lookup::{BlockLookup, LookupLevel};
use fabric::minecraft::Direction;
use fabric::server::blocks::BlockPos;

fn top_height(level: &impl LookupLevel, pos: BlockPos) -> fabric::Result<Option<i32>> {
    BlockLookup::parse("amber:height")
        .expect("constant ID")
        .find(level, pos, Some(Direction::Up))
}
```

Java consumers use Fabric's `BlockApiLookup` or `EntityApiLookup` with
`Integer.class` for the result and `Direction.class` for the context. The
bridge preserves every signed 32-bit value. A Java `null` result maps to
`None`. The entity variant uses `EntityLookup::register_for` with a registered
`MobKey`. Its provider also receives the entity's numeric ID for this game
session. Use `EntityLookup::find` with a live supported entity view.

Providers are function pointers receiving owned inputs. Returning `None`
allows Fabric to try another applicable provider. Consumers resolve every
request again, including misses. Block queries avoid loading an absent chunk.

## Supply a fallback for another mod's type

You can extend your own lookup to support a block or entity registered
outside your namespace. Supply its namespaced key during common initialization.
The target can load later or be absent.

```rust
use fabric::content::{BlockKey, RegistrationError, lookup::BlockLookup};
use fabric::minecraft::Direction;

fn register_barrel() -> Result<(), RegistrationError> {
    BlockLookup::parse("amber:height")?.register_fallback_for(
        BlockKey::parse("minecraft:barrel")?,
        |query| (query.side == Some(Direction::Up)).then_some(query.position.y),
    )
}
```

Use `EntityLookup::register_fallback_for` with a `MobKey` for an entity type.
Fabric asks the direct provider first, even if it registered later. On a miss,
fallbacks run in registration order until one returns a value. Returning
`None` lets the next fallback try. A repeated fallback for the same lookup
and target returns `RegistrationError::Duplicate`. Block and entity lookups
can share a name. They have separate callback lists.

The generated adapter checks the current type on the owning server thread
before entering Rust. It retains only identifiers and callback slots. A
replaced block or a removed entity cannot reuse a previous answer.

## Register a flowing liquid

A liquid uses one fluid ID for its source and flowing states on Minecraft
26.4.1. This also reserves a liquid block under the same ID and a bucket item
with the suffix `_bucket`. Call `register` from your common initializer.

```rust
use fabric::content::{RegistrationError, fluid::{FluidKey, FluidType}};

pub fn register_nectar() -> Result<FluidKey<'static>, RegistrationError> {
    let liquid = FluidType::new("minecraft:block/water_still", "minecraft:block/water_flow")?
        .flow(10, 2, 3)
        .light(4)
        .tint(0xffffaa33);
    FluidKey::parse("amber:nectar")?.register(liquid)
}
```

The flow parameters are the delay in ticks (1–255), drop in level per
horizontal block (1–7) and maximum slope search distance (1–4). Light must be
between 0 and 15. Sources are finite unless you opt into `.renewable()`.
The ARGB tint applies to both sprites. This example uses sprites already in
the block atlas. Custom sprites must also be present in that atlas.

Implement `ClientModInitializer` even if its Rust body is empty. Cargo Fabric
installs the model through Fabric's client fluid renderer on that entrypoint.
Dedicated servers register the same fluid, block and bucket without loading
the renderer. Supply an item definition for the bucket under
`resources/assets/amber/items/nectar_bucket.json` along with language keys
`item.amber.nectar_bucket` and `block.amber.nectar`.

Use the returned `FluidKey` with `FluidPort`. Declaring a liquid alone does
not enable a storage or attach any providers. Minecraft uses this liquid's
own identity, so a water sprite does not add it to water tags.

## Expose a fluid tank

A registered block entity can expose one saved tank through
`FluidStorage.SIDED`. Amounts use Fabric droplets. One `BUCKET` is 81,000
droplets. A tank accepts one fluid variant at a time.

```rust
use fabric::content::{Block, BlockEntity, BlockKey, RegistrationError};
use fabric::content::fluid::{BUCKET, FluidTank};
use fabric::minecraft::Direction;

fn register_tank() -> Result<(), RegistrationError> {
    let tank = FluidTank::new(4 * BUCKET)
        .expect("positive capacity")
        .sides(&[Direction::Up, Direction::Down])
        .expect("known directions");
    let data = BlockEntity::new(0).fluid_tank(tank);
    BlockKey::parse("amber:tank")?.register(Block::new().block_entity(data))?;
    Ok(())
}
```

The default exposes all six faces. An empty face list disables sided access.
A query with `None` requests unrestricted storage in either case. A removed
tank refuses further insertions and extractions through an old handle.

## Move items or fluids

`InventoryPort` addresses `ItemStorage.SIDED`. `FluidPort` addresses
`FluidStorage.SIDED`. A port contains a position and an optional face. Each
operation looks up the current storage and returns an owned result.

```rust
use fabric::content::ItemKey;
use fabric::content::inventory::{InventoryPort, Transfer};
use fabric::content::lookup::LookupLevel;
use fabric::minecraft::Direction;
use fabric::server::blocks::BlockPos;

fn move_stone(
    level: &impl LookupLevel,
    source: BlockPos,
    destination: BlockPos,
) -> fabric::Result<Option<u64>> {
    let out = InventoryPort::new(source, Some(Direction::Down));
    let input = InventoryPort::new(destination, Some(Direction::Up));
    let stone = ItemKey::parse("minecraft:stone").expect("constant ID");
    out.move_to(level, input, stone, 16, Transfer::Exact)
}
```

The fluid equivalent takes a `FluidKey` and a droplet count. Choose two
independent storages. The bridge rejects the same block position and the same
storage instance, but different wrappers can expose shared contents, as with
two halves of a double chest.

| Policy | Return for 16 requested and 3 accepted | State after the call |
| --- | --- | --- |
| `Transfer::Simulate` | `Some(3)` | Unchanged |
| `Transfer::Exact` | `Some(0)` | Unchanged |
| `Transfer::UpTo` | `Some(3)` | Three transferred |

A missing storage returns `None`. A present storage refusing the operation
returns `Some(0)`. Invalid inputs, a wrong owner thread or a conflicting
active transaction produce an error. Amounts must fit a nonnegative Java
`long`. Simulation reports a possibility at the instant of the call. It does
not reserve capacity.

Use `move_to` for an atomic transfer. It performs both sides inside one
Fabric transaction. Separate `extract` and `insert` calls each finish their
own transaction. Use those one-sided operations only when your mod owns the
other side of the exchange.

`snapshot` returns an ordered collection of exposed views. Blank views carry
no key. Counts and capacities use the same units as the port. A view with
`has_components` describes a variant with a component patch. Transfers by
plain key use exact variants and leave patched items and fluids alone.
Storage views can share capacity. Summing every capacity may overstate the
available space. Encoded snapshots larger than 1 MiB return an error.

## Offer a fillable item

Register `amber:empty_flask` and
`amber:water_flask` as items before declaring the rule.

```rust
use fabric::content::{ItemKey, RegistrationError};
use fabric::content::fluid::{BUCKET, FluidKey, ItemFluid};
use fabric::event::FluidStorage;

fn register_flask() -> Result<(), RegistrationError> {
    let flask = ItemFluid::register(
        ItemKey::parse("amber:empty_flask")?,
        ItemKey::parse("amber:water_flask")?,
        FluidKey::parse("minecraft:water")?,
        BUCKET / 3,
    )?;
    FluidStorage::GENERAL_COMBINED_PROVIDER.register(move |_context| Ok(Some(flask)));
    Ok(())
}
```

A rule describes one empty item, one full item and an exact quantity of
plain fluid. The full item belongs to this mod. Multiple rules can share the
same empty item. The generated adapter filters by the live stack. It skips
absent listener results and retains matching rules in registration order,
including duplicates. Return `None` to decline a request. Avoid recursively
looking up `FluidStorage.ITEM` from its own provider.

Rust listeners return a copyable declaration. The adapter resolves the
selected declarations into Fabric storage on the calling thread. Filling
and draining use `ContainerItemContext.exchange` inside the caller's
transaction. The current stack must still match when the exchange occurs.

Call `FluidPort::fill_hand` to move fluid from the block into a held item,
or `FluidPort::drain_hand` for the reverse. Supply the live server player,
`InteractionHand`, fluid key, droplet count and transfer policy. The bridge
uses the player's level and a fresh hand lookup. A player cannot be a
spectator or a removed entity. The same rollback rules apply to both the
tank and the inventory.

## Persistent slotted inventories

Use `ItemStore` to expose slots to other Fabric mods and hoppers. The
provider stores real stacks with their components. Only a plain variant
matches an `InventoryPort` operation using a plain item key.

```rust
use fabric::content::{Block, BlockEntity, BlockKey, RegistrationError};
use fabric::content::inventory::ItemStore;
use fabric::minecraft::Direction;

fn register_crate() -> Result<(), RegistrationError> {
    let slots = ItemStore::new(9, 16)
        .expect("nine slots with a stack limit of 16")
        .sides(&[Direction::Down])
        .expect("known face");
    let entity = BlockEntity::new(0).item_store(slots);
    BlockKey::parse("amber:crate")?.register(Block::new().block_entity(entity))?;
    Ok(())
}
```

Use one to 54 slots and a limit of one to 99, subject to the item's own
stack limit. Java mods can request `ItemStorage.SIDED` with a declared face
or `null` and use the returned `SlottedStorage<ItemVariant>`. Reducing the
number of slots hides the extra stacks without discarding them. Restore
the old size to access them again.

A normal break drops the committed contents once. If a transaction is
changing the inventory at removal, the spill waits for its outermost
commit or abort. Chunk unloads preserve the inventory without dropping it.
World edits that suppress Minecraft's removal effects also suppress spills.

## Registered resource channels

A custom resource uses the mod's own whole units and needs no item, fluid
or game registry entry. One block can hold both a fluid tank and a resource
tank. The channel namespace belongs to the registering mod. Supply block
assets as usual.

```rust
use fabric::content::{Block, BlockEntity, BlockKey, RegistrationError};
use fabric::content::resource::{ResourceKey, ResourceTank};
use fabric::minecraft::Direction;

fn register_battery() -> Result<(), RegistrationError> {
    let charge = ResourceKey::parse("amber:charge")?;
    let tank = ResourceTank::new(charge, 1_000)
        .expect("positive capacity")
        .sides(&[Direction::Up, Direction::Down])
        .expect("known sides");
    let data = BlockEntity::new(0).resource_tank(tank);
    BlockKey::parse("amber:battery")?.register(Block::new().block_entity(data))?;
    Ok(())
}
```

Consumers construct `ResourcePort::new(charge, pos, Some(Direction::Up))`
and use `snapshot`, `insert`, `extract` or `move_to`. Both ends of a move must
use the same resource key. Amounts and capacities are limited to a positive
Java long, with zero permitted for a requested transfer. Unsided access uses
`None`. Choose stable, declared channel names because Fabric remembers
lookup identities globally.

A separate Java mod can request a
`BlockApiLookup<Storage<Identifier>, Direction>` at
`amber:rustfabric_resource/charge` with class tokens `Storage.class` and
`Direction.class`. The transferred identifier is `amber:charge`. A blank view
returns the reserved `rustfabric:empty`. Fabric transactions control every
movement, including nested changes through this lookup.

On load, lowering capacity preserves existing units and prevents further
insertion until room is available. If a nonempty channel's ID changes, its
old units remain saved and inaccessible until the old declaration returns.
Removing a block invalidates its provider. No automatic transfer into a
dropped item occurs.

See [block states and item data](blocks.md) for a switchable block, a ticking
counter and values that follow an inventory stack through a world save.

## Exercise the adapters

The [lifecycle fixture](../tests/fixtures/lifecycle/src/content.rs) pairs
Rust providers with a separate Java consumer in
[ContentTest](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ContentTest.java)
and [PickItemTest](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/PickItemTest.java).
Use the [test matrix](testing.md) for managed launches. Check the selected
JAR's bindings report for the expected lookups, mutations and helper classes.
A snapshot-only consumer should omit the transaction writer.
