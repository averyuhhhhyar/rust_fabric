//! Type defaults and instance modifiers. Minecraft owns the live attribute
//! instances, including command changes, save data and synchronization.
use super::{MobType, RegistrationError, write_key};
use std::collections::BTreeSet;

mod events;
pub use events::AttributeTarget;

/// Minecraft evaluates additions, then base multipliers, then total multipliers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Operation {
    AddValue = 0,
    AddMultipliedBase = 1,
    AddMultipliedTotal = 2,
}

/// A namespaced change to an attribute. Use [Attribute::modifiers] for
/// a mob's intrinsic modifiers, or [Modifier::apply_transient] to apply an
/// effect to an existing entity. Neither is saved as an acquired modifier.
#[derive(Clone, Copy, Debug)]
pub struct Modifier {
    id: &'static str,
    amount: f64,
    operation: Operation,
}

impl Modifier {
    pub const fn new(id: &'static str, amount: f64, operation: Operation) -> Self {
        Self {
            id,
            amount,
            operation,
        }
    }
}

/// A default for an existing attribute or a new ranged registry entry.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Attribute {
    id: &'static str,
    value: f64,
    range: Option<[f64; 2]>,
    synced: bool,
    modifiers: &'static [Modifier],
}

impl Attribute {
    /// Set the base for an existing key, e.g. `minecraft:max_health`.
    pub const fn existing(id: &'static str, base: f64) -> Self {
        Self {
            id,
            value: base,
            range: None,
            synced: false,
            modifiers: &[],
        }
    }

    /// Register a new ranged attribute owned by this mod. Declare it once.
    /// Other mobs may reference it with [Attribute::existing]. The default
    /// translation key is `attribute.<namespace>.<path>`.
    pub const fn ranged(
        id: &'static str,
        default: f64,
        min: f64,
        max: f64,
        sync_to_client: bool,
    ) -> Self {
        Self {
            range: Some([min, max]),
            synced: sync_to_client,
            ..Self::existing(id, default)
        }
    }

    /// Intrinsic modifier IDs must be unique for this attribute and owned
    /// by this mod. A modifier amount of 0.25 represents 25% for multipliers.
    pub const fn modifiers(mut self, modifiers: &'static [Modifier]) -> Self {
        self.modifiers = modifiers;
        self
    }
}

impl MobType {
    /// Customize Minecraft's base mob defaults. Define an attribute at most
    /// once per mob. Unknown existing keys fail registration at startup.
    pub fn attributes(mut self, attributes: &'static [Attribute]) -> Self {
        if !fabric_bindings::CONTENT_MOB_ATTRIBUTES {
            let _: crate::Result<()> =
                fabric_bindings::omitted("__rustfabric_use_v2[content.mob_attributes]__");
        }
        self.attributes = attributes;
        self
    }
}

pub(super) fn encode(
    owner: &str,
    attributes: &[Attribute],
    out: &mut Vec<u8>,
) -> Result<(), RegistrationError> {
    use RegistrationError::{DescriptorFull, InvalidAttribute};
    let owned = |id: &str| id.split_once(':').is_some_and(|(ns, _)| ns == owner);
    let mut seen = BTreeSet::new();
    out.push(u8::try_from(attributes.len()).map_err(|_| DescriptorFull)?);
    for a in attributes {
        if !a.value.is_finite() || !seen.insert(a.id) {
            return Err(InvalidAttribute);
        }
        write_key(a.id, out)?;
        out.extend(a.value.to_be_bytes());
        out.push(u8::from(a.range.is_some()) | (u8::from(a.synced) << 1));
        if let Some([min, max]) = a.range {
            if !owned(a.id)
                || !min.is_finite()
                || !max.is_finite()
                || !(min..=max).contains(&a.value)
            {
                return Err(InvalidAttribute);
            }
            out.extend(min.to_be_bytes());
            out.extend(max.to_be_bytes());
        }
        if out.len() > 65536 {
            return Err(DescriptorFull);
        }
        out.push(u8::try_from(a.modifiers.len()).map_err(|_| DescriptorFull)?);
        let mut ids = BTreeSet::new();
        for m in a.modifiers {
            if !owned(m.id) || !m.amount.is_finite() || !ids.insert(m.id) {
                return Err(InvalidAttribute);
            }
            write_key(m.id, out)?;
            out.extend(m.amount.to_be_bytes());
            out.push(m.operation as u8);
            if out.len() > 65536 {
                return Err(DescriptorFull);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ambiguous_defaults_and_invalid_modifiers() {
        const KEY: Attribute = Attribute::existing("minecraft:max_health", 32.);
        const BONUS: Modifier = Modifier::new("amber:vitality", 8., Operation::AddValue);
        const DOUBLE: &[Modifier] = &[BONUS, BONUS];
        const BAD: &[Modifier] = &[Modifier::new("other:vitality", 8., Operation::AddValue)];
        const INF: &[Modifier] = &[Modifier::new(
            "amber:vitality",
            f64::INFINITY,
            Operation::AddValue,
        )];
        for invalid in [
            Attribute::existing("amber:test", f64::NAN),
            Attribute::ranged("other:test", 0., 0., 5., true),
            Attribute::ranged("amber:test", 8., 0., 5., false),
            Attribute::ranged("amber:test", 0., 0., f64::INFINITY, true),
            KEY.modifiers(DOUBLE),
            KEY.modifiers(BAD),
            KEY.modifiers(INF),
        ] {
            assert_eq!(
                encode("amber", &[invalid], &mut Vec::new()),
                Err(RegistrationError::InvalidAttribute)
            );
        }
        assert!(encode("amber", &[KEY, KEY], &mut Vec::new()).is_err());
        let mut out = Vec::new();
        encode(
            "amber",
            &[Attribute::ranged("amber:test", 5., 0., 5., true)],
            &mut out,
        )
        .unwrap();
        assert_eq!(&out[..13], b"\x01\x00\x0aamber:test");
        assert_eq!(out[21], 3);
        assert_eq!(out.last(), Some(&0));
    }
}
