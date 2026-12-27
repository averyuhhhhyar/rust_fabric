use super::{FluidKey, ItemKey, RegistrationError};
use crate::content::batch::Batch;

thread_local! {
    static DESCRIPTORS: Batch = const { Batch::new() };
}

pub(in crate::content) fn initialize(owner: &'static str, run: impl FnOnce() -> i32) -> i32 {
    Batch::initialize(&DESCRIPTORS, owner, b"RFF1", run)
}

#[doc(hidden)]
pub fn take(out: &mut [u8]) -> i32 {
    DESCRIPTORS.with(|batch| batch.take(out))
}

/// A flowing liquid, its block, filled bucket and client model.
///
/// Sprites are namespaced block-atlas IDs without a file extension. Supply an
/// item model for the bucket in your mod's resources and implement
/// `ClientModInitializer` to register the model on clients.
///
/// ```no_run
/// use fabric::content::{RegistrationError, fluid::{FluidKey, FluidType}};
/// # fn register() -> Result<(), RegistrationError> {
/// let nectar = FluidKey::parse("amber:nectar")?;
/// nectar.register(
///     FluidType::new("minecraft:block/water_still", "minecraft:block/water_flow")?
///         .tint(0xffffaa33)
///         .flow(10, 2, 3)
///         .light(4)
/// )?;
/// # Ok(()) }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct FluidType<'a> {
    still: ItemKey<'a>,
    flowing: ItemKey<'a>,
    tint: Option<u32>,
    delay: u8,
    decay: u8,
    slope: u8,
    light: u8,
    renewable: bool,
}

impl<'a> FluidType<'a> {
    /// By default the liquid flows every five ticks, loses one level per
    /// horizontal block, searches four blocks for slopes and is not renewable.
    pub fn new(still: &'a str, flowing: &'a str) -> Result<Self, RegistrationError> {
        Ok(Self {
            still: ItemKey::parse(still)?,
            flowing: ItemKey::parse(flowing)?,
            tint: None,
            delay: 5,
            decay: 1,
            slope: 4,
            light: 0,
            renewable: false,
        })
    }

    /// Set a constant ARGB tint for both sprites.
    pub const fn tint(mut self, argb: u32) -> Self {
        self.tint = Some(argb);
        self
    }

    /// Allow two adjacent source blocks to form a new source over solid
    /// ground or another source of the same liquid.
    pub const fn renewable(mut self) -> Self {
        self.renewable = true;
        self
    }

    /// Delay in ticks (1–255), horizontal decay (1–7), and maximum slope
    /// search distance (1–4). Registration rejects invalid settings.
    pub const fn flow(mut self, ticks: u8, decay: u8, slope: u8) -> Self {
        self.delay = ticks;
        self.decay = decay;
        self.slope = slope;
        self
    }

    /// Block light, from 0 (default) through 15.
    pub const fn light(mut self, level: u8) -> Self {
        self.light = level;
        self
    }
}

impl<'a> FluidKey<'a> {
    /// Register during common initialization. Both source and flowing states
    /// use this ID. Reserve the same ID in the block registry and the ID with
    /// `_bucket` appended in the item registry.
    pub fn register(self, liquid: FluidType<'_>) -> Result<Self, RegistrationError> {
        if !fabric_bindings::CONTENT_CUSTOM_FLUIDS {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.custom_fluids]__");
            return std::hint::black_box(Err(RegistrationError::OutsideInitializer));
        }
        self.declare(liquid)
    }

    fn declare(self, liquid: FluidType<'_>) -> Result<Self, RegistrationError> {
        if liquid.delay == 0
            || !(1..=7).contains(&liquid.decay)
            || !(1..=4).contains(&liquid.slope)
            || liquid.light > 15
        {
            return Err(RegistrationError::InvalidFluidSettings);
        }
        let flags = u8::from(liquid.renewable) | u8::from(liquid.tint.is_some()) << 1;
        let mut body = vec![liquid.delay, liquid.decay, liquid.slope, liquid.light];
        if let Some(argb) = liquid.tint {
            body.extend(argb.to_be_bytes());
        }
        for sprite in [liquid.still, liquid.flowing] {
            let bytes = sprite.as_str().as_bytes();
            let len = u16::try_from(bytes.len()).map_err(|_| RegistrationError::DescriptorFull)?;
            body.extend(len.to_be_bytes());
            body.extend(bytes);
        }
        DESCRIPTORS.with(|batch| batch.push_record(self.as_str(), None, flags, &body))?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_settings_without_claiming_ids_or_emitting_records() {
        let key = FluidKey::parse("amber:nectar").unwrap();
        let settings = FluidType::new("x:a", "y:b").unwrap();
        assert_eq!(
            FluidType::new("X:a", "y:b"),
            Err(RegistrationError::InvalidKey)
        );
        assert_eq!(
            key.declare(settings),
            Err(RegistrationError::OutsideInitializer)
        );
        assert_eq!(
            initialize("amber", || {
                for invalid in [
                    settings.flow(0, 1, 1),
                    settings.flow(1, 0, 1),
                    settings.flow(1, 8, 1),
                    settings.flow(1, 1, 0),
                    settings.flow(1, 1, 5),
                    settings.light(16),
                ] {
                    assert_eq!(
                        key.declare(invalid),
                        Err(RegistrationError::InvalidFluidSettings)
                    );
                }
                let foreign = FluidKey::parse("other:oil").unwrap();
                assert_eq!(
                    foreign.declare(settings),
                    Err(RegistrationError::ForeignNamespace)
                );
                assert_eq!(
                    key.declare(settings.tint(0xff123456).light(15).renewable()),
                    Ok(key)
                );
                assert_eq!(key.declare(settings), Err(RegistrationError::Duplicate));
                0
            }),
            0
        );
        let mut data = [0; 64];
        let len = take(&mut data);
        assert_eq!(
            &data[..len as usize],
            b"RFF1\0\x0camber:nectar\x03\x05\x01\x04\x0f\xff\x12\x34\x56\0\x03x:a\0\x03y:b"
        );
        assert_eq!(take(&mut data), -1);
    }
}
