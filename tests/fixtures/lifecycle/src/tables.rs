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
    register_family()?;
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
        // The chime's own dynamic classifier declines away from the world floor.
        // A sealed block below the chime exercises both static directions.
        use fabric::content::tables::{FireOdds, PathDecision, land_path_at};
        let below = BlockPos::new(at.x, at.y - 1, at.z);
        let bright = BlockKey::parse("rustfabric_lifecycle:bright").unwrap();
        let frost = BlockKey::parse("rustfabric_lifecycle:frostfire").unwrap();
        let wood = BlockKey::parse("minecraft:oak_planks").unwrap();
        let absent = BlockKey::parse("rustfabric_lifecycle:absent").unwrap();
        if land_path_at(level, at, false)? != Some(PathDecision::Dynamic(None))
            || land_path_at(level, BlockPos::new(at.x, i32::MAX, at.z), false)?.is_some()
            || wood.fire_odds(level, None)?
                != Some(FireOdds {
                    ignite: 5,
                    burn: 20,
                })
            || bright.fire_odds(level, None)?
                != Some(FireOdds {
                    ignite: 7,
                    burn: 33,
                })
            || bright.fire_odds(level, Some(frost))?
                != Some(FireOdds {
                    ignite: 12,
                    burn: 42,
                })
            || wood.fire_odds(level, Some(frost))? != Some(FireOdds { ignite: 0, burn: 0 })
            || wood.fire_odds(level, Some(bright))?.is_some()
            || absent.fire_odds(level, None)?.is_some()
        {
            return Ok(InteractionResult::Fail);
        }
        if land_path_at(level, below, false)? == Some(PathDecision::Static(Some(LandPath::Fire))) {
            return Ok(
                if land_path_at(level, below, true)?
                    == Some(PathDecision::Static(Some(LandPath::FireInNeighbor)))
                {
                    InteractionResult::Consume
                } else {
                    InteractionResult::Fail
                },
            );
        }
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

fn register_family() -> Result<(), RegistrationError> {
    use fabric::content::tables::CopperStages;
    let weathering = CopperStages {
        unaffected: block!(
            "rustfabric_lifecycle:plate",
            model = "minecraft:block/copper_block"
        )?
        .register(Block::new().weathering(CopperAge::Unaffected))?,
        exposed: block!(
            "rustfabric_lifecycle:exposed_plate",
            model = "minecraft:block/exposed_copper"
        )?
        .register(Block::new().weathering(CopperAge::Exposed))?,
        weathered: block!(
            "rustfabric_lifecycle:weathered_plate",
            model = "minecraft:block/weathered_copper"
        )?
        .register(Block::new().weathering(CopperAge::Weathered))?,
        oxidized: block!(
            "rustfabric_lifecycle:oxidized_plate",
            model = "minecraft:block/oxidized_copper"
        )?
        .register(Block::new().weathering(CopperAge::Oxidized))?,
    };
    let waxed = CopperStages {
        unaffected: block!(
            "rustfabric_lifecycle:waxed_plate",
            model = "minecraft:block/copper_block"
        )?
        .register(Block::new())?,
        exposed: block!(
            "rustfabric_lifecycle:waxed_exposed_plate",
            model = "minecraft:block/exposed_copper"
        )?
        .register(Block::new())?,
        weathered: block!(
            "rustfabric_lifecycle:waxed_weathered_plate",
            model = "minecraft:block/weathered_copper"
        )?
        .register(Block::new())?,
        oxidized: block!(
            "rustfabric_lifecycle:waxed_oxidized_plate",
            model = "minecraft:block/oxidized_copper"
        )?
        .register(Block::new().light(11).switchable(|state| Some(!state.lit)))?,
    };

    weathering.register_weathering(waxed)?;
    assert_eq!(
        weathering.register_weathering(waxed),
        Err(RegistrationError::Duplicate)
    );
    waxed.oxidized.static_land_path(|state| {
        match (state.lit, state.light_emission, state.neighbor) {
            (Some(true), 11, false) => Some(LandPath::Fire),
            (Some(true), 11, true) => Some(LandPath::FireInNeighbor),
            (Some(false), 0, false) => Some(LandPath::Open),
            _ => None,
        }
    })?;
    assert_eq!(
        waxed.oxidized.land_path(None, Some(LandPath::Fire)),
        Err(RegistrationError::Duplicate)
    );
    Ok(())
}
