//! No Java source in the mod. The GameTest observes the installed items.
use fabric::{
    content::{CreativeTab, Item, ItemKey, Rarity, RegistrationError},
    minecraft::{
        InteractionHand, InteractionResult, ItemId, Level, Player, Registry, cached_items,
    },
};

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

pub(super) fn register() -> Result<(), RegistrationError> {
    assert!(cached_items().is_none());
    ItemKey::parse("rustfabric_lifecycle:plain")?.register(Item::new)?;
    let gem = ItemKey::parse(GEM)?.register(|| {
        Item::new()
            .stacks_to(16)
            .rarity(Rarity::Rare)
            .fire_resistant()
            .on_use(use_gem)
            .creative_tab(CreativeTab::INGREDIENTS)
    })?;
    assert_eq!(gem.register(Item::new), Err(RegistrationError::Duplicate));
    ItemKey::parse("rustfabric_lifecycle:tool")?.register(|| {
        Item::new()
            .durability(300)
            .creative_tab(CreativeTab::TOOLS_AND_UTILITIES)
            .on_use(|_, _, _| Ok(InteractionResult::Consume))
    })?;
    assert!(cached_items().is_none());
    Ok(())
}

pub(super) fn check(items: &Registry<ItemId>) {
    assert_eq!(items.key(items.id(GEM).unwrap()), GEM);
    let late = ItemKey::parse("rustfabric_lifecycle:late").unwrap();
    assert_eq!(
        late.register(Item::new),
        Err(RegistrationError::OutsideInitializer)
    );
    assert!(items.id(late.as_str()).is_none());
}
