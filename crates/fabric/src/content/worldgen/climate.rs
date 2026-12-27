//! Declarative Fabric biome changes. The selector is evaluated when biome
//! registries are built. No world handle or worker callback crosses the ABI.

use super::{BiomeSelector, ItemKey, RegistrationError};

/// Replace selected climate fields while preserving other settings. Changes
/// apply everywhere a biome occurs, including other dimensions.
///
/// ```no_run
/// use fabric::content::{BiomePatch, RegistrationError, mob::Biomes};
///
/// fn adjust() -> Result<(), RegistrationError> {
///     BiomePatch::new()
///         .precipitation(true)
///         .temperature(0.25)
///         .downfall(0.8)
///         .water_color([0x28, 0x78, 0x85])
///         .register("amber:rain", Biomes::Tag("amber:wetlands"))
/// }
/// ```
#[must_use]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BiomePatch {
    precipitation: Option<bool>,
    temperature: Option<f32>,
    downfall: Option<f32>,
    water: Option<[u8; 3]>,
    grass: Option<[u8; 3]>,
    foliage: Option<[u8; 3]>,
}

impl BiomePatch {
    pub const fn new() -> Self {
        Self {
            precipitation: None,
            temperature: None,
            downfall: None,
            water: None,
            grass: None,
            foliage: None,
        }
    }

    /// Enable or disable precipitation. The game still chooses rain or snow.
    pub const fn precipitation(mut self, enabled: bool) -> Self {
        self.precipitation = Some(enabled);
        self
    }

    /// Set a finite base temperature. Local terrain modifiers still apply.
    pub const fn temperature(mut self, value: f32) -> Self {
        self.temperature = Some(value);
        self
    }

    /// Set biome downfall in the inclusive range 0 to 1.
    pub const fn downfall(mut self, value: f32) -> Self {
        self.downfall = Some(value);
        self
    }

    pub const fn water_color(mut self, rgb: [u8; 3]) -> Self {
        self.water = Some(rgb);
        self
    }

    /// Override the base RGB tint before the local grass modifier and blending.
    pub const fn grass_color(mut self, rgb: [u8; 3]) -> Self {
        self.grass = Some(rgb);
        self
    }

    /// Override the standard foliage tint. Dry foliage has a separate tint.
    pub const fn foliage_color(mut self, rgb: [u8; 3]) -> Self {
        self.foliage = Some(rgb);
        self
    }

    /// Install at Fabric's replacement phase from common initialization.
    /// Use an ID unique among the mod's biome changes and placed features.
    pub fn register<'s>(
        self,
        id: &str,
        selector: impl Into<BiomeSelector<'s>>,
    ) -> Result<(), RegistrationError> {
        if !fabric_bindings::CONTENT_CLIMATE {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.climate]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        super::append(ItemKey::parse(id)?, selector, super::Change::Climate(self))
    }

    pub(super) fn encode(self, out: &mut Vec<u8>) -> Result<(), RegistrationError> {
        if self.temperature.is_some_and(|v| !v.is_finite())
            || self.downfall.is_some_and(|v| !(0.0..=1.0).contains(&v))
        {
            return Err(RegistrationError::InvalidBiomePatch);
        }
        let flags = self
            .precipitation
            .map_or(0, |rain| 1 | (u8::from(rain) << 1))
            | (u8::from(self.temperature.is_some()) << 2)
            | (u8::from(self.downfall.is_some()) << 3)
            | (u8::from(self.water.is_some()) << 4)
            | (u8::from(self.grass.is_some()) << 5)
            | (u8::from(self.foliage.is_some()) << 6);
        if flags == 0 {
            return Err(RegistrationError::InvalidBiomePatch);
        }
        out.push(flags);
        if let Some(v) = self.temperature {
            out.extend(v.to_be_bytes());
        }
        if let Some(v) = self.downfall {
            out.extend(v.to_be_bytes());
        }
        for rgb in [self.water, self.grass, self.foliage].into_iter().flatten() {
            out.extend(rgb);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_are_distinct_from_false_zero_and_black() {
        let base = BiomePatch::new();
        for (patch, expected) in [
            (base.precipitation(false), vec![1]),
            (base.precipitation(true), vec![3]),
            (base.temperature(0.), vec![4, 0, 0, 0, 0]),
            (base.downfall(0.), vec![8, 0, 0, 0, 0]),
            (base.water_color([0; 3]), vec![16, 0, 0, 0]),
        ] {
            let mut out = Vec::new();
            patch.encode(&mut out).unwrap();
            assert_eq!(out, expected);
        }
    }

    #[test]
    fn rgb_values_use_field_order() {
        let mut out = Vec::new();
        BiomePatch::new()
            .foliage_color([7, 8, 9])
            .water_color([1, 2, 3])
            .grass_color([4, 5, 6])
            .encode(&mut out)
            .unwrap();
        assert_eq!(out, [112, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn invalid_updates_do_not_consume_registration_slots() {
        let a = ItemKey::parse("a:rain").unwrap();
        let patch = BiomePatch::new();
        let stage = |p| {
            super::super::append(
                a,
                super::super::Biomes::End,
                super::super::Change::Climate(p),
            )
        };
        assert_eq!(
            super::super::initialize("a", || {
                for bad in [
                    patch,
                    patch.temperature(f32::NAN),
                    patch.temperature(f32::INFINITY),
                    patch.downfall(f32::NAN),
                    patch.downfall(-0.01),
                    patch.downfall(1.01),
                ] {
                    assert_eq!(stage(bad), Err(RegistrationError::InvalidBiomePatch));
                }
                stage(patch.downfall(1.)).unwrap();
                assert_eq!(
                    stage(patch.precipitation(false)),
                    Err(RegistrationError::Duplicate)
                );
                0
            }),
            0
        );
        let mut bytes = [0; 64];
        let n = super::super::take(&mut bytes);
        assert_eq!(
            &bytes[..n as usize],
            b"RFO5\0\x06a:rain\x12\x08\x3f\x80\x00\x00"
        );
        assert_eq!(
            stage(patch.precipitation(true)),
            Err(RegistrationError::OutsideInitializer)
        );
    }
}
