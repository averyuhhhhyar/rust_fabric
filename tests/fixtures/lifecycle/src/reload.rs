//! Observe a silent data reload via a game rule. Only the isolated natural
//! fixture supplies this file. Other worlds must see the empty-stack default.
use fabric::{
    content::{DataError, DataLayer, GameRule, RuleUpdate, ServerData},
    event::ServerLifecycleEvents,
    minecraft::MinecraftServer,
};

fn speed(stack: &[DataLayer<'_>]) -> Result<i32, String> {
    let Some(top) = stack.last() else {
        return Ok(0);
    };
    let n = str::from_utf8(top.bytes)
        .map_err(|_| "Expected UTF-8")?
        .trim()
        .parse::<i32>()
        .map_err(|_| "Invalid speed")?;
    if stack.len() != 2 || top.pack != "file/rf-priority" || stack[0].bytes != b"bad\n" || n != 8 {
        return Err("Unexpected pack ordering".into());
    }
    Ok(n)
}

fn report(
    server: &MinecraftServer<'_, '_>,
    data: &ServerData<i32>,
    signal: GameRule<i32>,
) -> fabric::Result<()> {
    let snapshot = data.current().expect("active server");
    let value = snapshot
        .value
        .as_deref()
        .copied()
        .expect("successful initial load");
    if value == 0 {
        assert!(snapshot.error.is_none());
        return Ok(());
    }
    let sign = match &snapshot.error {
        None => 1,
        Some(DataError::Rejected(message)) if message == "Invalid speed" => -1,
        cause => panic!("unexpected load error {cause:?}"),
    };
    inspect_tags(server, sign > 0)?;
    let code = sign * (snapshot.revision as i32 * 10 + value);
    assert_eq!(signal.set(server, code)?, RuleUpdate::Applied);
    Ok(())
}

pub fn register() {
    let signal = GameRule::integer(0, -10000, 10000)
        .register("rustfabric_lifecycle:reload_probe")
        .unwrap();
    let data = ServerData::register("rustfabric_lifecycle:rules/speed.txt", speed).unwrap();
    let startup = data.clone();
    ServerLifecycleEvents::SERVER_STARTED
        .register_local(move |server| report(server, &startup, signal));
    let reloaded = data.clone();
    ServerLifecycleEvents::END_DATA_PACK_RELOAD.register_local(move |server, _, success| {
        if success {
            report(server, &reloaded, signal)?
        }
        Ok(())
    });
    ServerLifecycleEvents::SERVER_STOPPED.register_local(move |_| {
        assert!(data.current().is_none());
        Ok(())
    });
}

// Reuse keys across the high pack, the lower-only reload and recovery.
// Numeric registry IDs and previous Holder sets must never decide this.
fn inspect_tags(server: &MinecraftServer<'_, '_>, priority: bool) -> fabric::Result<()> {
    use fabric::content::{
        BlockKey, EntryKey, ItemKey, TagKey,
        tags::{ConventionalBiomeTags, ConventionalBlockItemTags, registry},
    };

    let ore = ConventionalBlockItemTags::DIAMOND_ORES;
    let diamond = "minecraft:diamond_ore";
    assert!(
        ore.item
            .contains(server, ItemKey::parse(diamond).unwrap())?
    );
    assert!(
        ore.block
            .contains(server, BlockKey::parse(diamond).unwrap())?
    );
    assert!(!ore.item.contains(
        server,
        ItemKey::parse("rustfabric_lifecycle:absent").unwrap()
    )?);
    let plains = EntryKey::<registry::Biome>::parse("minecraft:plains").unwrap();
    assert!(ConventionalBiomeTags::IS_OVERWORLD.contains(server, plains)?);

    let name = "rustfabric_lifecycle:priority";
    let item = TagKey::<registry::Item>::parse(name).unwrap();
    let biome = TagKey::<registry::Biome>::parse(name).unwrap();
    let block = TagKey::<registry::Block>::parse(name).unwrap();
    let gem = ItemKey::parse("rustfabric_lifecycle:gem").unwrap();
    assert_eq!(item.contains(server, gem)?, priority);
    assert_eq!(biome.contains(server, plains)?, priority);
    assert!(!block.contains(server, BlockKey::parse(diamond).unwrap())?);
    Ok(())
}
