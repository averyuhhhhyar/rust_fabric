use fabric::content::{Food, Item, RegistrationError, item};

pub(super) fn register() -> Result<(), RegistrationError> {
    item!(
        "rustfabric_lifecycle:roll",
        texture = "minecraft:item/bread",
        en_us = "Grain Roll",
    )?
    .register(|| Item::new().stacks_to(16).food(Food::new(4, 0.5)))?;
    item!(
        "rustfabric_lifecycle:mint",
        texture = "minecraft:item/sweet_berries",
        en_us = "Sweet Mint",
    )?
    .register(|| Item::new().food(Food::new(1, 0.25).always_edible().consume_ticks(12)))?;
    Ok(())
}
