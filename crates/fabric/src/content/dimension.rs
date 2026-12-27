use super::{ItemKey, RegistrationError};

/// An owned dimension ID with no world handle. Keep the key across events and
/// resolve the level on the command thread for each operation. A declaration
/// contributes a data file, so the key alone does not promise a loaded level.
///
/// ```no_run
/// use fabric::content::{DimensionKey, RegistrationError, flat_dimension};
/// use fabric::server::commands::Context;
///
/// fn register() -> Result<DimensionKey<'static>, RegistrationError> {
///     flat_dimension!(
///         "amber:quarry",
///         biome = "minecraft:plains",
///         layers = [(1, "minecraft:bedrock"), (15, "minecraft:stone")],
///     )
/// }
///
/// fn read(source: &mut Context, key: DimensionKey<'_>) -> fabric::Result<Option<String>> {
///     key.with_level(source, |world| world.dimension())
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DimensionKey<'a>(ItemKey<'a>);

impl<'a> DimensionKey<'a> {
    /// Parse a qualified dimension ID, including an existing mod's dimension.
    pub fn parse(name: &'a str) -> Result<Self, RegistrationError> {
        ItemKey::parse(name).map(Self)
    }

    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }

    /// Temporarily route a command to the loaded level without teleportation.
    /// Coordinates are absolute and the original permission checks still apply.
    /// Returns `None` without invoking `run` for an unloaded or missing level.
    pub fn with_level<R>(
        self,
        context: &mut crate::server::commands::Context<'_, '_>,
        run: impl FnOnce(&mut crate::server::commands::Context<'_, '_>) -> crate::Result<R>,
    ) -> crate::Result<Option<R>> {
        context.with_level(self.as_str(), run)
    }
}
