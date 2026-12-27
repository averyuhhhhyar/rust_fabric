//! Reload a server data file without holding the game's pack manager.
//!
//! ```no_run
//! use fabric::content::ServerData;
//! use fabric::event::ServerLifecycleEvents;
//!
//! fn register() {
//!     let limit = ServerData::register("amber:config/limit.txt", |layers| {
//!         let Some(top) = layers.last() else { return Ok(4u8) };
//!         let text = str::from_utf8(top.bytes).map_err(|_| "Expected UTF-8")?;
//!         text.trim().parse::<u8>().map_err(|_| "Expected a byte".into())
//!     }).unwrap();
//!     ServerLifecycleEvents::SERVER_STARTED.register_local(move |_| {
//!         if let Some(snapshot) = limit.current() {
//!             println!("limit {:?}, load error {:?}", snapshot.value, snapshot.error);
//!         }
//!         Ok(())
//!     });
//! }
//! ```
//!
//! The identifier above addresses `data/amber/config/limit.txt` in every
//! enabled pack. Handle missing layers explicitly. Run small, pure decoders
//! on the owning thread. For background work pass an owned snapshot to a
//! worker. Server stop retires this handle's publication for that world.
//! Snapshots already handed to readers remain immutable Rust values.

use super::{ItemKey, RegistrationError};
use crate::{Result, event::ServerLifecycleEvents, minecraft::MinecraftServer};
use jni::{
    JValue, jni_sig, jni_str,
    objects::{Auto, JByteArray},
};
use std::{
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex},
    thread::{self, ThreadId},
};

/// One source in Minecraft's effective stack, in low-to-high priority order.
#[derive(Debug, Clone, Copy)]
pub struct DataLayer<'a> {
    pub pack: &'a str,
    pub bytes: &'a [u8],
}

/// Cause of the most recent rejected publication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataError {
    /// Minecraft itself rejected the reload.
    ReloadFailed,
    /// Opening or reading a resource failed.
    Read,
    /// The stack exceeds 64 providers, 1,024 bytes per provider name, or
    /// 1 MiB including the header and provider metadata.
    Limit,
    /// Invalid transport between the generated bridge and Rust.
    Malformed,
    /// The mod declined the new contents.
    Rejected(String),
    /// A decoder panic was contained before publication.
    Panicked,
}

/// A consistent view of one file. A failed attempt keeps the previous value
/// and revision, including revision zero when no load has succeeded yet.
#[derive(Debug)]
pub struct DataSnapshot<T> {
    pub revision: u64,
    pub value: Option<Arc<T>>,
    pub error: Option<DataError>,
}

type Publications<T> = HashMap<ThreadId, Arc<DataSnapshot<T>>>;

/// A data pack subscription. Each server owns its own publication, keyed by
/// its game thread. No game objects are retained.
pub struct ServerData<T>(Arc<Mutex<Publications<T>>>);

impl<T> Clone for ServerData<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

type Decoded<T> = std::result::Result<T, DataError>;

impl<T: Send + Sync + 'static> ServerData<T> {
    /// Subscribe in the common initializer. On startup and after a successful
    /// data pack reload, validate all layers together before replacing the
    /// previous value. Decoder errors affect this subscription only.
    pub fn register(
        name: &'static str,
        decode: impl Fn(&[DataLayer<'_>]) -> std::result::Result<T, String> + Send + Sync + 'static,
    ) -> std::result::Result<Self, RegistrationError> {
        let id = ItemKey::parse(name)?;
        if name.len() > 1024 || name.starts_with(".:") || name.starts_with("..:") {
            return Err(RegistrationError::InvalidKey);
        }
        let state = Self::new();
        let start = state.clone();
        let load = Arc::new(decode);
        let initial = load.clone();
        ServerLifecycleEvents::SERVER_STARTING.register_local(move |server| {
            start.begin();
            start.refresh(server, id, true, &*initial)
        });
        let reload = state.clone();
        ServerLifecycleEvents::END_DATA_PACK_RELOAD
            .register_local(move |server, _, success| reload.refresh(server, id, success, &*load));
        let stop = state.clone();
        ServerLifecycleEvents::SERVER_STOPPED.register_local(move |_| {
            stop.end();
            Ok(())
        });
        Ok(state)
    }

    /// Called from an owning server thread, e.g. in a local listener.
    /// Returns `None` on workers, outside the lifecycle, or after stop.
    /// This read involves no JVM transition.
    pub fn current(&self) -> Option<Arc<DataSnapshot<T>>> {
        self.0.lock().unwrap().get(&thread::current().id()).cloned()
    }

    fn new() -> Self {
        Self(Arc::new(Mutex::new(HashMap::new())))
    }

    fn begin(&self) {
        let initial = Arc::new(DataSnapshot {
            revision: 0,
            value: None,
            error: None,
        });
        let retired = self
            .0
            .lock()
            .unwrap()
            .insert(thread::current().id(), initial);
        drop(retired);
    }

    fn end(&self) {
        let retired = self.0.lock().unwrap().remove(&thread::current().id());
        drop(retired);
    }

    fn refresh(
        &self,
        server: &MinecraftServer<'_, '_>,
        id: ItemKey<'_>,
        success: bool,
        decode: &impl Fn(&[DataLayer<'_>]) -> std::result::Result<T, String>,
    ) -> Result<()> {
        self.attempt(success, || read(server, id), decode)
    }

    fn attempt(
        &self,
        success: bool,
        fetch: impl FnOnce() -> Result<Vec<u8>>,
        decode: impl FnOnce(&[DataLayer<'_>]) -> std::result::Result<T, String>,
    ) -> Result<()> {
        let Some(previous) = self.current() else {
            return Ok(());
        };
        let apply = || {
            if !success {
                return Ok(Err(DataError::ReloadFailed));
            }
            let bytes = fetch()?;
            Ok(parse(&bytes, decode))
        };
        let outcome = catch_unwind(AssertUnwindSafe(apply)).unwrap_or(Ok(Err(DataError::Panicked)));
        match outcome {
            Ok(value) => {
                self.publish(previous, value);
                Ok(())
            }
            Err(cause) => {
                self.publish(previous, Err(DataError::Read));
                Err(cause)
            }
        }
    }

    fn publish(&self, old: Arc<DataSnapshot<T>>, outcome: Decoded<T>) {
        let next = Arc::new(match outcome {
            Ok(value) => DataSnapshot {
                revision: old.revision.saturating_add(1),
                value: Some(Arc::new(value)),
                error: None,
            },
            Err(cause) => DataSnapshot {
                revision: old.revision,
                value: old.value.clone(),
                error: Some(cause),
            },
        });
        // A nested callback can stop, restart or complete another load.
        // Only commit if this attempt still owns that publication.
        let mut map = self.0.lock().unwrap();
        if let Some(current) = map.get_mut(&thread::current().id())
            && Arc::ptr_eq(current, &old)
        {
            *current = next;
        }
    }
}

fn read(server: &MinecraftServer<'_, '_>, key: ItemKey<'_>) -> Result<Vec<u8>> {
    if !fabric_bindings::CONTENT_SERVER_DATA {
        return fabric_bindings::omitted("__rustfabric_use_v2[content.server_data]__");
    }
    server.with_java(|java, object| {
        let id = Auto::new(java.env.new_string(key.as_str())?);
        let data = java
            .env
            .call_static_method(
                java.bridge,
                jni_str!("serverData"),
                jni_sig!("(Ljava/lang/Object;Ljava/lang/String;)[B"),
                &[JValue::Object(object.as_ref()), JValue::Object(&id)],
            )?
            .l()?;
        let data = Auto::new(java.env.cast_local::<JByteArray>(data)?);
        java.env.convert_byte_array(&*data)
    })
}

fn parse<T>(
    bytes: &[u8],
    decode: impl FnOnce(&[DataLayer<'_>]) -> std::result::Result<T, String>,
) -> Decoded<T> {
    if bytes.len() > 1 << 20 || bytes == [2] {
        return Err(DataError::Limit);
    }
    if bytes == [1] {
        return Err(DataError::Read);
    }
    let mut input = bytes.strip_prefix(b"RFD1").ok_or(DataError::Malformed)?;
    let mut layers = Vec::new();
    while !input.is_empty() {
        let (length, rest) = input.split_first_chunk::<2>().ok_or(DataError::Malformed)?;
        let length = usize::from(u16::from_be_bytes(*length));
        if layers.len() >= 64 || length > 1024 {
            return Err(DataError::Limit);
        }
        if length == 0 {
            return Err(DataError::Malformed);
        }
        let (name, rest) = rest.split_at_checked(length).ok_or(DataError::Malformed)?;
        let pack = str::from_utf8(name).map_err(|_| DataError::Malformed)?;
        let (size, rest) = rest.split_first_chunk::<4>().ok_or(DataError::Malformed)?;
        let (body, tail) = rest
            .split_at_checked(u32::from_be_bytes(*size) as usize)
            .ok_or(DataError::Malformed)?;
        layers.push(DataLayer { pack, bytes: body });
        input = tail;
    }
    decode(&layers).map_err(DataError::Rejected)
}

#[cfg(test)]
mod tests;
