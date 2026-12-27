//! Synchronous UTF-16 modifier chains. Keep one value per invocation, even
//! when a listener raises another event or registers another listener.
use super::{DispatchGuard, Key, List, Registered, Registry, add, listeners, lock_listener};
use fabric_runtime::jni::{
    Env,
    errors::{Error, Result},
    objects::{Auto, JCharArray, JObject, JObjectArray},
};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    string::FromUtf16Error,
    sync::{Arc, Mutex, RwLock},
};

type Handler = Arc<Mutex<dyn FnMut(&mut Message<'_>) -> Result<()> + Send>>;
static LISTENERS: Registry<Handler> = RwLock::new(BTreeMap::new());

/// An outgoing message modifier. Each listener receives the previous result.
/// Returning `Ok(None)` leaves it unchanged. Veto messages with the matching
/// `ALLOW_CHAT` or `ALLOW_COMMAND` event before modification begins.
#[derive(Clone, Copy)]
pub struct MessageModifier(pub(super) Key);

impl MessageModifier {
    /// Edit Unicode text. An unpaired UTF-16 surrogate skips Unicode listeners
    /// until the message becomes well formed. Use [Self::register_utf16] to
    /// handle every Java string, including these inputs.
    pub fn register(self, mut edit: impl FnMut(&str) -> Result<Option<String>> + Send + 'static) {
        self.listen(move |current| current.edit(&mut edit));
    }

    /// Modifiers always run synchronously on the invoking Java thread.
    pub fn register_local(self, edit: impl FnMut(&str) -> Result<Option<String>> + Send + 'static) {
        self.register(edit);
    }

    /// Edit Java UTF-16 code units without normalizing or replacing any input.
    /// These callbacks share registration order with [Self::register].
    pub fn register_utf16(
        self,
        mut edit: impl FnMut(&[u16]) -> Result<Option<Vec<u16>>> + Send + 'static,
    ) {
        self.listen(move |current| current.edit_units(&mut edit));
    }

    fn listen(self, edit: impl FnMut(&mut Message<'_>) -> Result<()> + Send + 'static) {
        add(&LISTENERS, self.0, Arc::new(Mutex::new(edit)));
    }
}

struct Message<'a> {
    units: Cow<'a, [u16]>,
    // Decode once per input, including a failed decode. A raw listener can
    // repair an invalid string for the following Unicode listeners.
    decoded: Option<std::result::Result<String, FromUtf16Error>>,
}

impl Message<'_> {
    fn edit(&mut self, listener: impl FnOnce(&str) -> Result<Option<String>>) -> Result<()> {
        let Ok(text) = self
            .decoded
            .get_or_insert_with(|| String::from_utf16(&self.units))
        else {
            return Ok(());
        };
        if let Some(next) = listener(text)? {
            self.units = Cow::Owned(next.encode_utf16().collect());
            *text = next;
        }
        Ok(())
    }

    fn edit_units(
        &mut self,
        listener: impl FnOnce(&[u16]) -> Result<Option<Vec<u16>>>,
    ) -> Result<()> {
        if let Some(next) = listener(&self.units)? {
            self.units = Cow::Owned(next);
            self.decoded = None;
        }
        Ok(())
    }
}

fn apply(callbacks: &List<Registered<Handler>>, original: &[u16]) -> Result<Option<Vec<u16>>> {
    let guard = DispatchGuard::enter();
    let mut current = Message {
        units: Cow::Borrowed(original),
        decoded: None,
    };
    callbacks.call(|f| lock_listener(&f.callback, guard.nested)?(&mut current))?;
    Ok(match current.units {
        Cow::Owned(next) if next != original => Some(next),
        _ => None,
    })
}

pub(super) fn dispatch<'local>(
    env: &mut Env<'local>,
    event: i32,
    raw: JObject<'local>,
) -> Result<u8> {
    let holder = Auto::new(env.cast_local::<JObjectArray<JCharArray>>(raw)?);
    if holder.len(env)? != 1 {
        return Err(Error::WrongObjectType);
    }
    let chars = Auto::new(holder.get_element(env, 0)?);
    let mut units = vec![0; chars.len(env)?];
    chars.get_region(env, 0, &mut units)?;
    let Some(result) = apply(&listeners(&LISTENERS, event), &units)? else {
        return Ok(0);
    };
    let output = Auto::new(JCharArray::new(env, result.len())?);
    output.set_region(env, 0, &result)?;
    holder.set_element(env, 0, &*output)?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        callback: impl FnMut(&mut Message<'_>) -> Result<()> + Send + 'static,
    ) -> Registered<Handler> {
        Registered {
            slot: 0,
            callback: Arc::new(Mutex::new(callback)),
        }
    }

    #[test]
    fn mixed_chain_repairs_then_preserves_exact_code_units() -> Result<()> {
        let malformed = [0xd800, 0, 0xdc00];
        let skip = entry(|current| current.edit(|_| panic!("unpaired surrogate was replaced")));
        let mut chain = List::One(skip.clone());
        assert_eq!(apply(&chain, &malformed)?, None);
        chain.push(entry(move |value| {
            value.edit_units(|input| {
                assert_eq!(input, malformed);
                Ok(Some("a\0🦀".encode_utf16().collect()))
            })
        }));
        chain.push(entry(|value| {
            value.edit(|input| {
                assert_eq!(input, "a\0🦀");
                Ok(Some("changed".into()))
            })
        }));
        chain.push(entry(|value| {
            value.edit_units(|input| {
                assert!(input.iter().copied().eq("changed".encode_utf16()));
                Ok(Some(vec![0xdc00]))
            })
        }));
        chain.push(skip);
        assert_eq!(apply(&chain, &malformed)?, Some(vec![0xdc00]));
        chain.push(entry(move |value| {
            value.edit_units(|_| Ok(Some(malformed.to_vec())))
        }));
        assert_eq!(apply(&chain, &malformed)?, None);
        Ok(())
    }

    #[test]
    fn reentry_never_waits_or_replaces_the_outer_value() -> Result<()> {
        let shared = Arc::new(Mutex::new(List::Empty));
        let weak = Arc::downgrade(&shared);
        let first = entry(move |current| {
            let registry = weak.upgrade().unwrap();
            let inner = registry.lock().unwrap().clone();
            assert!(matches!(apply(&inner, &[9]), Err(Error::TryLock)));
            let other = List::One(entry(|message| message.edit_units(|_| Ok(Some(vec![])))));
            assert_eq!(apply(&other, &[8])?, Some(vec![]));
            registry
                .lock()
                .unwrap()
                .push(entry(|message| message.edit_units(|_| Ok(Some(vec![4])))));
            current.edit_units(|units| {
                assert_eq!(units, [1]);
                Ok(Some(vec![2]))
            })
        });
        shared.lock().unwrap().push(first);
        let snapshot = || shared.lock().unwrap().clone();
        assert_eq!(apply(&snapshot(), &[1])?, Some(vec![2]));
        assert_eq!(apply(&snapshot(), &[1])?, Some(vec![4]));
        assert!(!super::super::DISPATCHING.get());
        Ok(())
    }
}
