# Item events

Register shared item callbacks from the common initializer. A callback can use its borrowed game objects only during the invocation. Copy the values you need before scheduling any asynchronous work.

## Cursor and slot writes

`ItemClickBehaviorCallback::EVENT` supplies the hovered stack, slot, held stack, cursor, action and player in that order. Both stacks can be empty. The first listener to return `EventResult::Allow` or `EventResult::Deny` ends the chain. Allow keeps vanilla handling, Deny suppresses it and Pass defers to the next listener.

Before swapping items, check the slot's `is_active`, `may_pickup`, `may_place` and `max_stack_size_with_item_stack` results for the actual player and incoming stack. `allow_modification` checks pickup and placement of the current contents. `cursor.set(hovered)?` returns `false` when the cursor rejects the write. Only replace the slot after acceptance. Use `slot.set_by_player_with_item_stack_item_stack(held, hovered)?` to supply the incoming and previous stacks to the slot's player-specific handler. These are two separate writes. A failure of the second operation does not roll back the first. Read `cursor.stack()?` and `slot.item()?` again to observe their current values.

Fabric can call this event on both sides. Creative inventory menu handling runs on the client. Keep client prediction consistent with server decisions.

## Enchantment metadata

`EnchantmentEvents::ALLOW_ENCHANTING` supplies an `EnchantmentHolder`, the target stack and an enchanting context. Check `is_bound()` before using `registered_name()`. A direct holder can be bound but have no registry key. In that case Minecraft returns `"[unregistered]"`. Use `TriState::Default` to let a later listener decide.

For registry loads, `EnchantmentEvents::MODIFY_WITH_LOOKUP` supplies the enchantment key, builder, source and registry lookup. `builder.build(&key.identifier()?)?` returns a borrowed `fabric::minecraft::Enchantment`. Read the minimum and maximum levels, level-dependent costs, weight, anvil cost and item eligibility from that view. Creating a preview does not replace the registry entry.

## Defaults for typed components

Declare the component once. Apply defaults whenever Fabric supplies the live modification context. The following initializer helper assumes the mod ID is `amber` and its item is already registered.

```rust
use fabric::{
    content::{ItemComponent, ItemKey, RegistrationError},
    event::DefaultItemComponentEvents,
};

fn register() -> Result<(), RegistrationError> {
    let uses = ItemComponent::<i32>::register("amber:uses")?;
    let wand = ItemKey::parse("amber:wand")?;
    DefaultItemComponentEvents::MODIFY.register(move |context| {
        uses.set_default(context, wand, 0)?;
        Ok(())
    });
    Ok(())
}
```

Later listeners can replace or clear an earlier default with `set_default` or `remove_default`. Both methods return false for an unknown item or air. Zero and false are component values. Removing a default leaves it absent. Existing stacks can still have explicit overrides. Inventory writes through `ItemComponent::set` require the live server owner, exact stack and current slot.

See [the item decisions](../tests/fixtures/lifecycle/src/expanded.rs), [component defaults](../tests/fixtures/lifecycle/src/components.rs), [cursor tests](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/PickItemTest.java) and [component tests](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ContentTest.java).
