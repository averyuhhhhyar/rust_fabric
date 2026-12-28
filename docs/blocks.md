# Register blocks and store item data

The examples below use the mod ID `amber`. Run the registration functions
from the common initializer so that the server and client declare matching
registry entries. Keep saved IDs and value types stable between releases.

## Choose the owner of each value

| Example | Storage | Update |
| --- | --- | --- |
| Lamp orientation and light | Block state | Place, rotate, mirror or activate |
| Machine counter | Block entity | Tick in a loaded, ticking server chunk |
| Uses left on an item | Stack component | Check the current inventory slot on the server |

### A lamp with eight visible states

```rust
use fabric::content::{Block, BlockKey, Item, RegistrationError};

fn lamp() -> Result<(), RegistrationError> {
    let lamp = Block::new()
        .strength(2.0, 5.0)
        .light(13)
        .switchable(|state| Some(!state.lit));
    BlockKey::parse("amber:lamp")?.register(lamp)?.register_item(Item::new)?;
    Ok(())
}
```

The block faces the player at placement and starts unlit. The server calls
the Rust function on empty-hand use with an owned position, horizontal
facing and current light state. Return `Some(true)` or `Some(false)` to
choose the next state, or `None` to pass the interaction through. The
server checks that the observed block state still matches before applying
a decision. The configured light level applies only when lit.

Supply all four horizontal directions with both values of `lit`.
Use the [fixture's blockstate variants](../tests/fixtures/lifecycle/resources/assets/rustfabric_lifecycle/blockstates/dial.json)
as a starting point for `assets/amber/blockstates/lamp.json`. Put a matching
[item definition](../tests/fixtures/lifecycle/resources/assets/rustfabric_lifecycle/items/dial.json)
in `assets/amber/items/lamp.json` and add `block.amber.lamp` to the language
file. Use `register_item` to opt into the matching block item.

### A counter at each position

```rust
use fabric::content::{Block, BlockEntity, BlockKey, RegistrationError};

fn machine() -> Result<(), RegistrationError> {
    let counter = BlockEntity::new(0).server_tick(|tick| {
        if tick.game_time % 20 == 0 {
            tick.data.saturating_add(1)
        } else {
            tick.data
        }
    });
    BlockKey::parse("amber:machine")?.register(Block::new().block_entity(counter))?;
    Ok(())
}
```

The placed instance starts at zero. On load, an existing saved number takes
precedence. Returning the same value avoids dirtying a clean block entity.
The callback receives primitive values and can retain a copy. To respond
to a player using this machine, use `Block::on_use`. The separate
`switchable` mode rejects both a block entity and an additional use handler.

See [lookups and transfers](transfers.md) to add sided storage, expose a
tank or register a custom flowing liquid.

## Add a synchronized value to an inventory stack

```rust
use fabric::content::{ItemComponent, RegistrationError};
use fabric::minecraft::Player;

fn register_uses() -> Result<ItemComponent<i32>, RegistrationError> {
    ItemComponent::register("amber:uses")
}

fn increment(uses: ItemComponent<i32>, player: &Player<'_, '_>) -> fabric::Result<()> {
    let inventory = player.inventory()?;
    let slot = inventory.selected_slot()?;
    let stack = inventory.stack(slot)?;
    if !stack.is_empty()? {
        let value = uses.get(&stack)?.unwrap_or(0);
        uses.set(player, slot, &stack, value.saturating_add(1))?;
    }
    Ok(())
}
```

Retain the typed key returned by `register_uses`. Call `increment` on the
server in a local player callback. Resolve the stack again on every call.
The stack and player must belong to the same callback frame. A write
compares the live inventory entry with the exact stack that was read,
so replacing a slot with another copy of the same item rejects the write.
An empty stack or out-of-range index also rejects the change. To retry,
reread the new stack and decide whether the action still applies.

Both `set` and `remove` return the previous value. A read on either endpoint
returns `None` for an absent value. The signed 32-bit and boolean codecs
preserve zero and false. These components follow the stack through copies,
inventory synchronization and world saves. Their values are visible to
clients. For private server-side player data, see
[entity attachments](../crates/fabric/src/content/attachment.rs).

The [component fixture](../tests/fixtures/lifecycle/src/components.rs)
uses two keys in one item callback. The [dedicated tests](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ContentTest.java)
check stack identity and copying. The [client tests](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ComponentChecks.java)
exercise synchronization and clearing a saved value after reconnect.
Run these fixtures through the [managed test matrix](testing.md).

## Register a copper family and state-dependent paths

Use [CopperStages](../crates/fabric/src/content/tables/copper.rs) for a complete
set of four weathering blocks and four waxed counterparts. Give each weathering
block its corresponding `CopperAge`, register all eight blocks, then call
`weathering.register_weathering(waxed)?` in the common initializer. Reserve the
individual `oxidizes_to` and `waxable_as` methods for partial chains. An endpoint
already assigned to a family cannot also belong to an individual chain.

For a fixed pair of traversal decisions, use `BlockKey::land_path`.
[BlockKey::static_land_path](../tests/fixtures/lifecycle/src/tables.rs)
evaluates your closure at registration for all 96 combinations of light level,
neighbor status and absent, false or true `LIT`. Return `None` to delegate to
the game. Pathfinding then reads the table directly. Use `dynamic_land_path`
when a decision also needs a position or world bounds.

## Let villagers collect an item

The game reads the `minecraft:villager_picks_up` item tag. Define a group in
your mod namespace in the common initializer with
`fabric::content::item_tag!("amber:gatherable", values = ["amber:grain"]);`.
Append that group in `resources/data/minecraft/tags/item/villager_picks_up.json`
so other mods and vanilla retain their entries.

```json
{"values":["#amber:gatherable"]}
```
