//! Real stack component reads and writes, including stale inventory views.
use fabric::{
    content::{Item, ItemComponent, ItemKey, RegistrationError},
    minecraft::{InteractionHand, InteractionResult, Level, Player},
};
use std::sync::OnceLock;

type Keys = (ItemComponent<i32>, ItemComponent<bool>);
static KEYS: OnceLock<Keys> = OnceLock::new();

pub(super) fn register() {
    let counter = ItemComponent::<i32>::register("rustfabric_lifecycle:counter").unwrap();
    assert_eq!(
        ItemComponent::<bool>::register("rustfabric_lifecycle:counter"),
        Err(RegistrationError::Duplicate)
    );
    let locked = ItemComponent::<bool>::register("rustfabric_lifecycle:locked").unwrap();
    KEYS.set((counter, locked)).unwrap();
    let egg = ItemKey::parse("rustfabric_lifecycle:glider_spawn_egg").unwrap();
    let plain = ItemKey::parse("rustfabric_lifecycle:plain").unwrap();
    fabric::event::DefaultItemComponentEvents::MODIFY.register(move |context| {
        assert!(counter.set_default(context, egg, i32::MAX)?);
        assert!(locked.set_default(context, egg, false)?);
        assert!(counter.set_default(context, plain, 7)?);
        Ok(())
    });
    let air = ItemKey::parse("minecraft:air").unwrap();
    let missing = ItemKey::parse("rustfabric_lifecycle:absent").unwrap();
    fabric::event::DefaultItemComponentEvents::MODIFY.register(move |context| {
        assert!(!counter.set_default(context, air, 1)?);
        assert!(!counter.set_default(context, missing, 1)?);
        assert!(counter.set_default(context, egg, 0)?);
        assert!(counter.remove_default(context, plain)?);
        Ok(())
    });
    ItemKey::parse("rustfabric_lifecycle:counter")
        .unwrap()
        .register(|| Item::new().on_use(use_counter))
        .unwrap();
}

fn use_counter(
    player: &Player<'_, '_>,
    level: &Level<'_, '_>,
    hand: InteractionHand,
) -> fabric::Result<InteractionResult> {
    assert_eq!(hand, InteractionHand::MainHand);
    let (count, locked) = *KEYS.get().unwrap();
    let inventory = player.inventory()?;
    let slot = inventory.selected_slot()?;
    let stack = inventory.stack(slot)?;
    let alias = player.main_hand_item()?;
    let current = count.get(&stack)?;
    let active = locked.get(&alias)?;
    assert!(count.set(player, -1, &stack, 3).is_err());
    assert!(locked.remove(player, i32::MAX, &stack).is_err());
    if level.is_client_side()? {
        assert!(count.set(player, slot, &stack, 0).is_err());
        assert_eq!(count.get(&stack)?, current);
        return Ok(InteractionResult::Success);
    }
    let other = inventory.stack((slot + 1) % 9)?;
    assert!(count.set(player, slot, &other, 10).is_err());
    let free = inventory.free_slot()?;
    if free >= 0 {
        let empty = inventory.stack(free)?;
        assert_eq!(count.get(&empty)?, None);
        assert!(count.set(player, free, &empty, 5).is_err());
    }
    match (current, active) {
        (None, None) => {
            assert_eq!(count.set(player, slot, &alias, 0)?, None);
            assert_eq!(count.get(&stack)?, Some(0));
            assert_eq!(count.set(player, slot, &stack, i32::MIN)?, Some(0));
            assert_eq!(locked.set(player, slot, &stack, false)?, None);
            assert_eq!(count.get(&alias)?, Some(i32::MIN));
            assert_eq!(locked.get(&alias)?, Some(false));
        }
        (Some(i32::MIN), Some(false)) => {
            assert_eq!(count.remove(player, slot, &alias)?, Some(i32::MIN));
            assert_eq!(count.remove(player, slot, &stack)?, None);
            assert_eq!(locked.remove(player, slot, &stack)?, Some(false));
            assert_eq!(count.get(&stack)?, None);
            assert_eq!(locked.get(&alias)?, None);
        }
        _ => panic!("Unexpected component state"),
    }
    Ok(InteractionResult::SuccessServer)
}
