//! Item food and consumption settings for vanilla eating behavior.
use super::{Item, RegistrationError};

/// Food restores hunger points (two points per drumstick). The game computes
/// saturation as twice the nutrition times the saturation modifier and caps it
/// at the new hunger level. Zero nutrition is valid.
///
/// ```
/// use fabric::content::{Food, Item, ItemKey, RegistrationError};
/// fn register() -> Result<(), RegistrationError> {
///     ItemKey::parse("amber:berry")?.register(|| {
///         Item::new().food(Food::new(3, 0.4).consume_ticks(12))
///     })?;
///     Ok(())
/// }
/// ```
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct Food {
    nutrition: u8,
    saturation_modifier: f32,
    ticks: Option<u16>,
    always_edible: bool,
}

impl Food {
    /// Use the game's default eating duration. The saturation modifier
    /// and resulting saturation must be finite and nonnegative.
    pub const fn new(nutrition: u8, saturation_modifier: f32) -> Self {
        Self {
            nutrition,
            saturation_modifier,
            ticks: None,
            always_edible: false,
        }
    }

    /// Permit consumption at a full hunger bar.
    pub const fn always_edible(mut self) -> Self {
        self.always_edible = true;
        self
    }

    /// Use a positive duration in game ticks, at 20 ticks per second.
    pub const fn consume_ticks(mut self, ticks: u16) -> Self {
        self.ticks = Some(ticks);
        self
    }

    pub(super) fn validate(self) -> Result<(), RegistrationError> {
        if self.ticks == Some(0) {
            return Err(RegistrationError::InvalidEatingDuration);
        }
        if !self.saturation_modifier.is_finite()
            || self.saturation_modifier < 0.0
            || !(2.0 * f32::from(self.nutrition) * self.saturation_modifier).is_finite()
        {
            return Err(RegistrationError::InvalidSaturation);
        }
        Ok(())
    }

    pub(super) const SIZE: usize = 8;

    pub(super) fn encode(self, bytes: &mut Vec<u8>) {
        bytes.extend([self.nutrition, u8::from(self.always_edible)]);
        bytes.extend(self.saturation_modifier.to_be_bytes());
        bytes.extend(self.ticks.unwrap_or_default().to_be_bytes());
    }
}

impl Item {
    /// Install the game's food and consumable components. Food uses the
    /// vanilla eating action, so it cannot override [Item::on_use] or
    /// be a spawn egg, a placeable block or a damageable item.
    pub fn food(mut self, food: Food) -> Self {
        if !fabric_bindings::CONTENT_FOOD {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.food]__");
        }
        self.food = Some(food);
        self
    }
}
