use fabric::content::{
    Block, BlockKey, ItemKey, RegistrationError, block,
    tables::{CopperAge, LandPath},
};

pub fn register() -> Result<(), RegistrationError> {
    let bright = block!(
        "rustfabric_lifecycle:bright",
        model = "minecraft:block/copper_block"
    )?
    .register(Block::new().weathering(CopperAge::Unaffected))?;
    let patina = block!(
        "rustfabric_lifecycle:patina",
        model = "minecraft:block/exposed_copper"
    )?
    .register(Block::new().weathering(CopperAge::Exposed))?;
    let sealed = block!(
        "rustfabric_lifecycle:sealed",
        model = "minecraft:block/copper_block"
    )?
    .register(Block::new())?;
    bright.oxidizes_to(patina)?.waxable_as(sealed)?;
    assert_eq!(
        patina.oxidizes_to(bright),
        Err(RegistrationError::InvalidTableRule)
    );
    assert_eq!(bright.waxable_as(sealed), Err(RegistrationError::Duplicate));
    assert_eq!(
        BlockKey::parse("minecraft:stone")?.flammable(10, 3),
        Err(RegistrationError::ForeignNamespace)
    );
    assert_eq!(
        sealed.land_path(None, None),
        Err(RegistrationError::InvalidTableRule)
    );
    sealed
        .flammable(9, 40)?
        .land_path(Some(LandPath::Fire), Some(LandPath::FireInNeighbor))?;
    ItemKey::parse("rustfabric_lifecycle:plain")?.villager_compostable()?;
    Ok(())
}
