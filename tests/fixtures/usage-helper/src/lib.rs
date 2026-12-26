//! A real dependency with generic code, a macro, dynamic dispatch and unused calls.
use fabric::minecraft::client::Minecraft;

#[inline(never)]
pub fn check_items(client: &Minecraft<'_, '_>, key: impl AsRef<str>) -> fabric::Result<()> {
    let table = client.items()?;
    let key = key.as_ref();
    assert_eq!(table.key(table.id(key).unwrap()), key);
    assert!(std::ptr::eq(table, client.items()?));
    Ok(())
}

#[macro_export]
macro_rules! check_blocks {
    ($client:expr) => {{
        let table = $client.blocks()?;
        assert_eq!(
            table.key(table.id("minecraft:stone").unwrap()),
            "minecraft:stone"
        );
        assert!(std::ptr::eq(table, $client.blocks()?));
    }};
}

pub trait Check {
    fn inspect(&self, client: &Minecraft<'_, '_>) -> fabric::Result<()>;
}
pub struct ServerCheck;
impl Check for ServerCheck {
    fn inspect(&self, client: &Minecraft<'_, '_>) -> fabric::Result<()> {
        assert!(!client.has_singleplayer_server()?);
        Ok(())
    }
}

// Must type-check, but must never keep any screen, player or stack binding.
pub fn unused(client: &Minecraft<'_, '_>) -> fabric::Result<()> {
    if client.screen()?.is_some()
        && let Some(player) = client.player()?
    {
        std::hint::black_box(player.inventory()?.stack(0)?.snapshot()?);
    }
    Ok(())
}
