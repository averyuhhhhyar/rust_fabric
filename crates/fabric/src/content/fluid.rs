//! Sided Fabric fluid storage. Amounts are droplets, not millibuckets. Lookups are
//! performed on demand and never keep a world or a JVM object alive. All world
//! access must happen on the server thread outside another storage transaction.
//!
//! ```no_run
//! use fabric::{content::{BlockEntity, fluid::{BUCKET, FluidTank}}, minecraft::Direction};
//! let tank = FluidTank::new(4 * BUCKET).unwrap().sides(&[Direction::Up, Direction::North]).unwrap();
//! let block = BlockEntity::new(0).fluid_tank(tank);
//! ```

use super::{
    ItemKey, RegistrationError,
    lookup::{LookupLevel, side_index},
};
use crate::{Result, minecraft::Direction, server::blocks::BlockPos};
use jni::{
    JValue,
    errors::Error,
    jni_sig, jni_str,
    objects::{Auto, JByteArray},
};

mod item;
pub use item::ItemFluid;
pub(super) use item::initialize;
#[doc(hidden)]
pub use item::take as item_fluids;

/// One Minecraft bucket, in Fabric transfer units.
pub const BUCKET: u64 = 81_000;

/// Fixed capacity for one persistent tank per block entity.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FluidTank {
    pub(super) capacity: i64,
    pub(super) mask: u8,
}

impl FluidTank {
    /// Reject zero and values that cannot be represented by a Java long.
    pub const fn new(droplets: u64) -> Option<Self> {
        if droplets == 0 || droplets > i64::MAX as u64 {
            return None;
        }
        Some(Self {
            capacity: droplets as i64,
            mask: 0x3f,
        })
    }

    /// Expose only these faces. A lookup without a face accesses the full tank
    /// in accordance with FluidStorage.SIDED. An empty list permits only that lookup.
    pub fn sides(mut self, sides: &[Direction]) -> Option<Self> {
        self.mask = 0;
        for &side in sides {
            self.mask |= 1 << side_index(Some(side)).ok()?;
        }
        Some(self)
    }
}

/// A namespaced, component-free fluid. The bridge never substitutes a default
/// fluid for an unknown name and never strips metadata to match an extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FluidKey<'a>(ItemKey<'a>);

impl<'a> FluidKey<'a> {
    pub fn parse(key: &'a str) -> std::result::Result<Self, RegistrationError> {
        ItemKey::parse(key).map(Self)
    }
    pub const fn as_str(self) -> &'a str {
        self.0.as_str()
    }
}

/// A single view in storage iteration order. Composite stores may expose
/// the same backing capacity through multiple views; do not sum capacities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FluidView {
    /// The namespaced base fluid, or None for a blank slot.
    pub fluid: Option<String>,
    /// Component-bearing variants cannot be transferred using a bare FluidKey.
    pub has_components: bool,
    pub amount: u64,
    pub capacity: u64,
}

/// Each movement runs inside exactly one Fabric transaction.
#[derive(Debug, Clone, Copy)]
#[repr(i32)]
pub enum Transfer {
    /// Report the amount that could be moved, then abort all changes.
    Simulate = 0,
    /// Commit the actual amount moved, even when less than requested.
    UpTo = 1,
    /// Abort any partial movement and return zero unless the request was met.
    Exact = 2,
}

/// An address, not a live handle. None denotes full access ignoring face restrictions.
#[derive(Debug, Clone, Copy)]
pub struct FluidPort {
    pub position: BlockPos,
    pub side: Option<Direction>,
}

impl FluidPort {
    pub const fn new(position: BlockPos, side: Option<Direction>) -> Self {
        Self { position, side }
    }

    /// None means no accessible storage at this loaded address. Empty views
    /// remain visible. Fail on invalid data or snapshots over 1 MiB.
    pub fn snapshot(self, level: &impl LookupLevel) -> Result<Option<Vec<FluidView>>> {
        if !fabric_bindings::CONTENT_FLUID_READ {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluid_read]__");
        }
        let p = self.position;
        let side = side_index(self.side)?;
        level.access_level(|java, world| {
            let data = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("fluidSnapshot"),
                    jni_sig!("(Ljava/lang/Object;IIII)[B"),
                    &[
                        JValue::Object(world),
                        JValue::Int(p.x),
                        JValue::Int(p.y),
                        JValue::Int(p.z),
                        JValue::Int(side),
                    ],
                )?
                .l()?;
            if data.is_null() {
                return Ok(None);
            }
            let data = Auto::new(java.env.cast_local::<JByteArray>(data)?);
            decode(&java.env.convert_byte_array(&*data)?).map(Some)
        })
    }

    /// Insert up to `amount` droplets. None means absent storage. Zero means
    /// the storage was found but accepted nothing under the requested policy.
    pub fn insert(
        self,
        level: &impl LookupLevel,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_FLUID_INSERT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluids.insert.v1]__");
        }
        self.transfer(level, fluid, amount, policy, true)
    }

    /// Extract only the named plain fluid, returning the amount transferred.
    /// Semantics for absent and refusing storage match insert.
    pub fn extract(
        self,
        level: &impl LookupLevel,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
    ) -> Result<Option<u64>> {
        if !fabric_bindings::CONTENT_FLUID_EXTRACT {
            return fabric_bindings::omitted("__rustfabric_use_v2[content.fluids.extract.v1]__");
        }
        self.transfer(level, fluid, amount, policy, false)
    }

    fn transfer(
        self,
        level: &impl LookupLevel,
        fluid: FluidKey<'_>,
        amount: u64,
        policy: Transfer,
        insert: bool,
    ) -> Result<Option<u64>> {
        let p = self.position;
        let face = side_index(self.side)?;
        let amount = i64::try_from(amount).map_err(|_| Error::WrongObjectType)?;
        level.access_level(|java, world| {
            let key = Auto::new(java.env.new_string(fluid.as_str())?);
            let n = java
                .env
                .call_static_method(
                    java.bridge,
                    jni_str!("fluidTransfer"),
                    jni_sig!("(Ljava/lang/Object;IIIILjava/lang/String;JIZ)J"),
                    &[
                        JValue::Object(world),
                        JValue::Int(p.x),
                        JValue::Int(p.y),
                        JValue::Int(p.z),
                        JValue::Int(face),
                        JValue::Object(&key),
                        JValue::Long(amount),
                        JValue::Int(policy as i32),
                        JValue::Bool(insert),
                    ],
                )?
                .j()?;
            match n {
                -1 => Ok(None),
                0.. if n <= amount => Ok(Some(n as u64)),
                _ => Err(Error::WrongObjectType),
            }
        })
    }
}

fn decode(mut input: &[u8]) -> Result<Vec<FluidView>> {
    fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
        let (value, rest) = bytes.split_at_checked(n).ok_or(Error::WrongObjectType)?;
        *bytes = rest;
        Ok(value)
    }
    fn quantity(bytes: &mut &[u8]) -> Result<u64> {
        let n = i64::from_be_bytes(take(bytes, 8)?.try_into().unwrap());
        u64::try_from(n).map_err(|_| Error::WrongObjectType)
    }
    if input.len() > 1 << 20 {
        return Err(Error::WrongObjectType);
    }
    let mut result = Vec::new();
    while !input.is_empty() {
        let length = u16::from_be_bytes(take(&mut input, 2)?.try_into().unwrap()) as usize;
        let key = take(&mut input, length)?;
        let has_components = match take(&mut input, 1)?[0] {
            0 => false,
            1 => true,
            _ => return Err(Error::WrongObjectType),
        };
        let amount = quantity(&mut input)?;
        let capacity = quantity(&mut input)?;
        let fluid = if key.is_empty() {
            if has_components || amount != 0 {
                return Err(Error::WrongObjectType);
            }
            None
        } else {
            let key = str::from_utf8(key).map_err(|_| Error::WrongObjectType)?;
            FluidKey::parse(key).map_err(|_| Error::WrongObjectType)?;
            Some(key.to_owned())
        };
        result.push(FluidView {
            fluid,
            has_components,
            amount,
            capacity,
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capacity_and_sides_are_checked_at_the_boundary() {
        assert!(FluidTank::new(0).is_none());
        assert!(FluidTank::new(1 << 63).is_none());
        let all = FluidTank::new(i64::MAX as u64).unwrap();
        assert_eq!(all.mask, 63);
        assert_eq!(all.sides(&[]).unwrap().mask, 0);
        assert_eq!(
            all.sides(&[Direction::Up, Direction::West, Direction::Up])
                .unwrap()
                .mask,
            18
        );
        assert!(all.sides(&[Direction::Unknown(2)]).is_none());
    }
    #[test]
    fn views_are_independent_and_truncation_is_rejected() {
        let mut data = b"\0\x0fminecraft:water\x01".to_vec();
        data.extend(33_u64.to_be_bytes());
        data.extend(BUCKET.to_be_bytes());
        for end in 1..data.len() {
            assert!(decode(&data[..end]).is_err())
        }
        let pos = data.len();
        data.extend([0; 11]);
        data.extend(55_u64.to_be_bytes());
        let views = decode(&data).unwrap();
        assert_eq!(
            views[0],
            FluidView {
                fluid: Some("minecraft:water".into()),
                has_components: true,
                amount: 33,
                capacity: BUCKET
            }
        );
        assert_eq!(
            views[1],
            FluidView {
                fluid: None,
                has_components: false,
                amount: 0,
                capacity: 55
            }
        );
        data[pos + 10] = 1;
        assert!(decode(&data).is_err());
        data[pos + 10] = 0;
        data[pos + 11] = 0x80;
        assert!(decode(&data).is_err());
    }
}
