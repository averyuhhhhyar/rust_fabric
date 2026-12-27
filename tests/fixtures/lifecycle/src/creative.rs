//! Rust-only tab construction. Keep the late-registered bucket in the list
//! to catch any eager item resolution before all content is installed.
use fabric::content::{CreativeTab, ItemKey, RegistrationError, TabPlacement, TabVisibility};

pub fn register() -> Result<(), RegistrationError> {
    let gem = ItemKey::parse("rustfabric_lifecycle:gem")?;
    let plain = ItemKey::parse("rustfabric_lifecycle:plain")?;
    let tool = ItemKey::parse("rustfabric_lifecycle:tool")?;
    let brick = ItemKey::parse("rustfabric_lifecycle:beacon_brick")?;
    let egg = ItemKey::parse("rustfabric_lifecycle:glider_spawn_egg")?;
    let bucket = ItemKey::parse("rustfabric_lifecycle:nectar_bucket")?;
    let diamond = ItemKey::parse("minecraft:diamond")?;
    let emerald = ItemKey::parse("minecraft:emerald")?;
    let absent = ItemKey::parse("minecraft:iron_ingot")?;
    let title = "itemGroup.rustfabric_lifecycle.samples";
    let samples = CreativeTab::parse("rustfabric_lifecycle:samples")?;
    assert_eq!(
        samples.register("bad key", gem),
        Err(RegistrationError::InvalidTabTitle)
    );
    assert_eq!(
        CreativeTab::INGREDIENTS.register(title, gem),
        Err(RegistrationError::ForeignNamespace)
    );
    samples.register(title, gem)?;
    assert_eq!(
        samples.register(title, gem),
        Err(RegistrationError::Duplicate)
    );
    assert_eq!(
        samples.append(&[gem, gem]),
        Err(RegistrationError::InvalidTabItems)
    );
    samples
        .append(&[gem, tool])?
        .modify(
            TabPlacement::Prepend,
            TabVisibility::TabOnly,
            &[brick, plain],
        )?
        .modify(
            TabPlacement::Before(tool),
            TabVisibility::SearchOnly,
            &[egg],
        )?
        .modify(
            TabPlacement::After(gem),
            TabVisibility::Both,
            &[bucket, diamond],
        )?
        .modify(
            TabPlacement::Before(absent),
            TabVisibility::TabOnly,
            &[emerald],
        )?;
    CreativeTab::INGREDIENTS
        .modify(TabPlacement::Before(gem), TabVisibility::TabOnly, &[brick])?
        .modify(TabPlacement::After(gem), TabVisibility::SearchOnly, &[egg])?;
    Ok(())
}
