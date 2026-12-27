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

Live verification of the general combined provider is pending. This example
targets the event-enabled build. Register `amber:empty_flask` and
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

## Exercise the adapters

The [lifecycle fixture](../tests/fixtures/lifecycle/src/content.rs) pairs
Rust providers with a separate Java consumer in
[ContentTest](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ContentTest.java)
and [PickItemTest](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/PickItemTest.java).
Use the [test matrix](testing.md) for managed launches. Check the selected
JAR's bindings report for the expected lookups, mutations and helper classes.
A snapshot-only consumer should omit the transaction writer.
