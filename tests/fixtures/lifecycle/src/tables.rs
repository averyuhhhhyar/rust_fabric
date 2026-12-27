use fabric::content::{
    Block, BlockKey, ItemKey, RegistrationError, block,
    tables::{CopperAge, LandPath},
};

pub fn register() -> Result<(), RegistrationError> {
    use fabric::content::tags::{TagKey, registry};
    let tag = TagKey::<registry::Block>::parse("rustfabric_lifecycle:flash")?;
    tag.flammable(7, 33)?;
    assert_eq!(tag.flammable(7, 33), Err(RegistrationError::Duplicate));
    use fabric::content::SoundKey;
    SoundKey::parse("rustfabric_lifecycle:button")?.register(None)?;
    SoundKey::parse("rustfabric_lifecycle:relay")?.register(Some(8.0))?;
    register_ring()?;
    BlockKey::parse("rustfabric_lifecycle:dial")?.dynamic_land_path(|q| {
        match (q.light_emission, q.neighbor) {
            (13, false) => Some(LandPath::Fire),
            (13, true) => Some(LandPath::FireInNeighbor),
            _ => None,
        }
    })?;
    BlockKey::parse("rustfabric_lifecycle:chime")?.dynamic_land_path(|q| {
        (q.position.y == q.min_y && q.height > 0).then_some(LandPath::Blocked)
    })?;
    let gift = fabric::content::LootTableKey::parse("rustfabric_lifecycle:gifts/farmer")?;
    fabric::content::VillagerProfessionKey::parse("minecraft:farmer")?.hero_gift(gift)?;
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
    let flame = block!(
        "rustfabric_lifecycle:frostfire",
        model = "minecraft:block/fire_floor0"
    )?
    .register_fire(Block::new().light(9))?;
    flame.set_tag(&tag, 12, 42)?;
    flame.set_block(sealed, 0, 0)?;
    assert_eq!(
        flame.set_block(sealed, 1, 2),
        Err(RegistrationError::Duplicate)
    );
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

fn register_ring() -> Result<(), RegistrationError> {
    use fabric::{content::GameEventKey, minecraft::InteractionResult, server::blocks::BlockPos};
    const RING: &str = "rustfabric_lifecycle:ring";
    let key = GameEventKey::parse(RING)?;
    assert_eq!(
        key.register(16, Some(16)),
        Err(RegistrationError::InvalidGameEvent)
    );
    key.register(16, Some(9))?;
    GameEventKey::parse("rustfabric_lifecycle:unheard")?.register(16, Some(5))?;
    GameEventKey::parse("rustfabric_lifecycle:silent")?.register(5, None)?;
    block!(
        "rustfabric_lifecycle:chime",
        model = "minecraft:block/amethyst_block"
    )?
    .register(Block::new().on_use(|_, level, pos| {
        let at = BlockPos::new(pos.x()?, pos.y()?, pos.z()?);
        let key = GameEventKey::parse(RING).unwrap();
        if GameEventKey::parse("rustfabric_lifecycle:no_event")
            .unwrap()
            .emit(level, at)?
            || key.emit(level, BlockPos::new(at.x, i32::MAX, at.z))?
            || !key.emit(level, at)?
        {
            return Ok(InteractionResult::Fail);
        }
        Ok(InteractionResult::SuccessServer)
    }))?;
    Ok(())
}
