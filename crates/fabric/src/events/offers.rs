//! Combine provider answers in subscription order. Listeners get facts about
//! the current stack. Only the Java storage implementing Fabric transactions
//! retains the original container, never a Rust callback or worker.
use super::{DispatchGuard, Key, List, Registry, add, listeners};
use crate::content::fluid::ItemFluid;
use fabric_runtime::jni::{
    Env,
    errors::{Error, Result},
    objects::{Auto, JIntArray, JObject, JObjectArray, JString},
};
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

/// Description of the item presented to Fabric's combined storage provider.
/// A blank variant has no identifier. Component-bearing items are reported
/// to listeners, but the built-in exchange rules decline them without loss.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FluidContainer<'a> {
    pub item: Option<&'a str>,
    pub amount: u64,
    pub has_components: bool,
}

type Provide = Arc<dyn Fn(FluidContainer<'_>) -> Result<Option<ItemFluid>> + Send + Sync>;
static PROVIDERS: Registry<Provide> = RwLock::new(BTreeMap::new());

#[derive(Clone, Copy)]
pub struct FluidProviders(pub(super) Key);
impl FluidProviders {
    /// None skips this entry. Repeat answers contribute repeat storage views.
    /// Provide a rule declared during this mod's initialization.
    pub fn register(
        self,
        provide: impl Fn(FluidContainer<'_>) -> Result<Option<ItemFluid>> + Send + Sync + 'static,
    ) {
        add(&PROVIDERS, self.0, Arc::new(provide));
    }
}

fn collect<T: Clone>(
    entries: &List<T>,
    invoke: impl Fn(&T) -> Result<Option<i32>>,
) -> Result<Vec<i32>> {
    let mut slots = Vec::new();
    entries.call(|entry| {
        if let Some(slot) = invoke(entry)? {
            slots.push(slot);
        }
        Ok(())
    })?;
    Ok(slots)
}

pub(super) fn dispatch<'local>(
    env: &mut Env<'local>,
    id: i32,
    [item, out, ..]: [JObject<'local>; 6],
    [amount, components, ..]: [i64; 4],
) -> Result<u8> {
    let _guard = DispatchGuard::enter();
    let item = if item.is_null() {
        None
    } else {
        let raw = Auto::new(env.cast_local::<JString>(item)?);
        Some(raw.try_to_string(env)?)
    };
    let input = FluidContainer {
        item: item.as_deref(),
        amount: u64::try_from(amount).map_err(|_| Error::WrongObjectType)?,
        has_components: match components {
            0 => false,
            1 => true,
            _ => return Err(Error::WrongObjectType),
        },
    };
    let slots = collect(&listeners(&PROVIDERS, id), |entry| {
        (entry.callback)(input).map(|value| value.map(ItemFluid::slot))
    })?;
    if slots.is_empty() {
        return Ok(0);
    }
    let output = Auto::new(env.cast_local::<JObjectArray>(out)?);
    let values = Auto::new(JIntArray::new(env, slots.len())?);
    values.set_region(env, 0, &slots)?;
    output.set_element(env, 0, &*values)?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_answers_are_not_coalesced_or_short_circuited() -> Result<()> {
        let mut listeners = List::Empty;
        assert!(collect(&listeners, |entry| Ok(*entry))?.is_empty());
        for answer in [None, Some(2), Some(0), None, Some(2)] {
            listeners.push(answer);
        }
        assert_eq!(collect(&listeners, |entry| Ok(*entry))?, [2, 0, 2]);
        Ok(())
    }
}
