//! Model loading runs on resource workers. There is no live Java model view.
//! The only cross-thread state is an immutable list of Rust listeners.
use super::{DispatchGuard, Key, List, publish};
use fabric_runtime::jni::{
    Env,
    errors::{Error, Result},
    objects::{Auto, JObject, JString},
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fmt,
    sync::{Arc, OnceLock},
};

/// Geometry relative to the model received from Fabric at this particular stage.
/// Input undoes a previous Rust vote at this stage. It does not undo earlier
/// stages or changes made by other mods.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Geometry {
    #[default]
    Input,
    /// Remove the rendered geometry. Preserve block particles and item properties.
    Hidden,
}

/// Ambient occlusion of a resource model. Input keeps Fabric's original value,
/// including an absent value inherited from the parent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Occlusion {
    #[default]
    Input,
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutsideClientInit;
impl fmt::Display for OutsideClientInit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("register model modifiers during client initialization")
    }
}
impl std::error::Error for OutsideClientInit {}

type Modifier = Arc<dyn Fn(&str, u8) -> Result<u8> + Send + Sync>;
type Batch = BTreeMap<i32, List<Modifier>>;
thread_local! {
    static SETUP:RefCell<Option<Batch>>=const{RefCell::new(None)};
}
static READY: OnceLock<Batch> = OnceLock::new();

pub(crate) fn initialize(run: impl FnOnce() -> i32) -> i32 {
    if READY.get().is_some() || SETUP.with_borrow(Option::is_some) {
        return -2;
    }
    SETUP.set(Some(BTreeMap::new()));
    let status = fabric_runtime::contain_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or(-2);
    let Some(batch) = SETUP.take() else { return -2 };
    if status >= 0 && READY.set(batch).is_err() {
        return -2;
    }
    status
}

fn register(key: Key, modify: Modifier) -> std::result::Result<(), OutsideClientInit> {
    // Preserve the discovery marker even when the probe lacks a setup phase.
    key.track();
    SETUP.with_borrow_mut(|setup| {
        let batch = setup.as_mut().ok_or(OutsideClientInit)?;
        publish(key, modify, |entry| {
            batch.entry(key.id).or_default().push(entry.callback)
        });
        Ok(())
    })
}

#[derive(Clone, Copy)]
pub struct GeometryModifier(pub(super) Key);
impl GeometryModifier {
    /// Receive the block or item identifier and the previous Rust decision.
    /// Return the input decision unchanged to preserve prior votes.
    pub fn register(
        self,
        modify: impl Fn(&str, Geometry) -> Result<Geometry> + Send + Sync + 'static,
    ) -> std::result::Result<(), OutsideClientInit> {
        register(
            self.0,
            Arc::new(move |id, current| {
                let value = match current {
                    0 => Geometry::Input,
                    1 => Geometry::Hidden,
                    _ => return Err(Error::WrongObjectType),
                };
                Ok(modify(id, value)? as u8)
            }),
        )
    }
}

#[derive(Clone, Copy)]
pub struct OcclusionModifier(pub(super) Key);
impl OcclusionModifier {
    /// Receive the model resource identifier and the previous Rust decision.
    pub fn register(
        self,
        modify: impl Fn(&str, Occlusion) -> Result<Occlusion> + Send + Sync + 'static,
    ) -> std::result::Result<(), OutsideClientInit> {
        register(
            self.0,
            Arc::new(move |id, current| {
                let value = match current {
                    0 => Occlusion::Input,
                    1 => Occlusion::Enabled,
                    2 => Occlusion::Disabled,
                    _ => return Err(Error::WrongObjectType),
                };
                Ok(modify(id, value)? as u8)
            }),
        )
    }
}

fn apply(modifiers: &List<Modifier>, key: &str) -> Result<u8> {
    let mut value = 0;
    modifiers.call(|modify| {
        value = modify(key, value)?;
        Ok(())
    })?;
    Ok(value)
}

pub(super) fn dispatch<'local>(
    env: &mut Env<'local>,
    id: i32,
    [key, ..]: [JObject<'local>; 6],
) -> Result<u8> {
    let _guard = DispatchGuard::enter();
    let modifiers = READY
        .get()
        .and_then(|all| all.get(&id))
        .ok_or(Error::WrongObjectType)?;
    if key.is_null() {
        return Err(Error::NullPtr("missing model resource key"));
    }
    let value = Auto::new(env.cast_local::<JString>(key)?);
    apply(modifiers, &value.try_to_string(env)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_modifiers_are_local_to_each_reload_and_reentrant() -> Result<()> {
        let first: Modifier = Arc::new(|key, previous| {
            assert_eq!(previous, 0);
            Ok(u8::from(key == "mod:void"))
        });
        let nested = List::One(first.clone());
        let mut list = List::One(first);
        list.push(Arc::new(move |key, previous| {
            assert_eq!(apply(&nested, "mod:ordinary")?, 0);
            assert_eq!(previous, u8::from(key == "mod:void"));
            Ok(previous)
        }));
        std::thread::scope(|scope| {
            let work = || {
                for _ in 0..100 {
                    assert_eq!(apply(&list, "mod:ordinary")?, 0);
                    assert_eq!(apply(&list, "mod:void")?, 1);
                }
                Ok(())
            };
            let worker = scope.spawn(work);
            work()?;
            worker.join().unwrap()
        })
    }
    #[test]
    fn registration_rejects_late_and_other_thread_calls() {
        let modifier = GeometryModifier(Key {
            id: 0,
            label: "",
            group: 0,
        });
        assert_eq!(
            modifier.register(|_, value| Ok(value)),
            Err(OutsideClientInit)
        );
        assert_eq!(
            initialize(|| {
                assert_eq!(initialize(|| 0), -2);
                std::thread::spawn(move || {
                    assert_eq!(modifier.register(|_, v| Ok(v)), Err(OutsideClientInit))
                })
                .join()
                .unwrap();
                -1
            }),
            -1
        );
        assert_eq!(
            modifier.register(|_, value| Ok(value)),
            Err(OutsideClientInit)
        );
    }
}
