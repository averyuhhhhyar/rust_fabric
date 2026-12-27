//! The game thread owns every JNI handle. Workers see event-local integer
//! indices and send typed read requests, never a JNIEnv or a local reference.
use super::{Arguments, Stored};
use jni::errors::{Error, Result};
use rayon::ThreadPool;
use std::{
    any::Any,
    cell::Cell,
    collections::HashMap,
    sync::{Arc, PoisonError, RwLock, mpsc},
};

#[derive(Hash, PartialEq, Eq)]
pub(crate) enum Argument {
    Number(u64),
    Text(String),
}

#[derive(Hash, PartialEq, Eq)]
struct Key {
    slot: usize,
    method: &'static str,
    arguments: Vec<Argument>,
}

type Request = Box<dyn for<'f, 'j> FnOnce(&mut Vec<Stored<'f, 'j>>, bool) -> bool + Send>;
type Cached = Box<dyn Any + Send + Sync>;

pub(super) enum Root {
    Empty,
    Text(Arc<str>),
    Object(for<'f> fn(Proxy<'f>) -> Stored<'f, 'f>),
}

pub struct Reader {
    roots: [Root; 6],
    scalars: [i64; 4],
    samples: super::EventSamples,
    requests: mpsc::Sender<Request>,
    cache: RwLock<HashMap<Key, Cached>>,
}

#[derive(Clone, Copy)]
pub(crate) struct Proxy<'frame> {
    reader: &'frame Reader,
    slot: usize,
}

impl<'frame> Proxy<'frame> {
    pub(super) fn slot_for(self, reader: Proxy<'_>) -> Result<usize> {
        if std::ptr::eq(self.reader, reader.reader) {
            Ok(self.slot)
        } else {
            Err(Error::WrongObjectType)
        }
    }

    pub(crate) fn child(self, slot: usize) -> Self {
        Self { slot, ..self }
    }

    /// Multiple workers can share cached values. Misses and writes pass
    /// through the same exclusive gate. The game thread never takes this lock.
    pub(crate) fn read<T: Clone + Send + Sync + 'static>(
        self,
        method: &'static str,
        arguments: Vec<Argument>,
        read: impl for<'f, 'j> FnOnce(&mut Vec<Stored<'f, 'j>>, usize) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let key = Key {
            slot: self.slot,
            method,
            arguments,
        };
        let cache = self
            .reader
            .cache
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(value) = cache.get(&key) {
            return value
                .downcast_ref::<T>()
                .cloned()
                .ok_or(Error::WrongObjectType);
        }
        drop(cache);
        let mut cache = self
            .reader
            .cache
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(value) = cache.get(&key) {
            return value
                .downcast_ref::<T>()
                .cloned()
                .ok_or(Error::WrongObjectType);
        }
        let result = self.request(read)?;
        cache.insert(key, Box::new(result.clone()));
        Ok(result)
    }

    /// Mutators can affect related objects. Invalidate all cached getters,
    /// including aliases, before issuing the write on the game thread.
    /// Only owned values or frame-table indices return to the worker.
    /// A failed write can still mutate Java state, so never restore old reads.
    pub(crate) fn write<T: Send + 'static>(
        self,
        write: impl for<'f, 'j> FnOnce(&mut Vec<Stored<'f, 'j>>, usize) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let mut cache = self
            .reader
            .cache
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        cache.clear();
        self.request(write)
    }

    fn request<T: Send + 'static>(
        self,
        read: impl for<'f, 'j> FnOnce(&mut Vec<Stored<'f, 'j>>, usize) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let slot = self.slot;
        let (reply, answer) = mpsc::sync_channel(1);
        let request = move |objects: &mut Vec<Stored<'_, '_>>, pending: bool| {
            let result = if pending {
                Err(Error::JavaException)
            } else {
                read(objects, slot)
            };
            let exception = matches!(result, Err(Error::JavaException));
            let _ = reply.send(result);
            exception
        };
        self.reader
            .requests
            .send(Box::new(request))
            .map_err(|_| Error::ObjectFreed)?;
        answer.recv().map_err(|_| Error::ObjectFreed)?
    }
}

impl Reader {
    pub fn arguments(&self) -> Arguments<'_, '_> {
        let slots = std::array::from_fn(|slot| match &self.roots[slot] {
            Root::Empty => Stored::Empty,
            Root::Text(text) => Stored::Text(Arc::clone(text)),
            Root::Object(project) => project(Proxy { reader: self, slot }),
        });
        Arguments {
            slots,
            scalars: self.scalars,
            samples: self.samples.clone(),
        }
    }
}

thread_local! {
    static SERVING: Cell<bool> = const { Cell::new(false) };
}

/// Java can reenter Rust during a getter. Nested events run inline so that
/// they never wait for a pool whose workers are waiting for this same getter.
pub fn serving() -> bool {
    SERVING.get()
}

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        SERVING.set(false);
    }
}

pub fn drive(
    input: Arguments<'_, '_>,
    pool: &ThreadPool,
    run: impl FnOnce(&Reader) -> Result<()> + Send,
) -> Result<()> {
    SERVING.set(true);
    let _guard = Guard;
    let (requests, pending) = mpsc::channel::<Request>();
    let (done, outcome) = mpsc::sync_channel(1);
    let roots = input.slots.each_ref().map(Stored::project);
    let scalars = input.scalars;
    let samples = input.samples;
    let mut objects = Vec::from(input.slots);
    let mut exception = false;
    pool.in_place_scope(|scope| {
        scope.spawn(move |_| {
            let reader = Reader {
                roots,
                scalars,
                samples,
                requests,
                cache: RwLock::default(),
            };
            let result = run(&reader);
            let _ = done.send(result);
        });
        // Only this thread touches the table and the original JNI frame.
        // Dropping the reader also closes this channel if a worker unwinds.
        for request in pending {
            exception |= request(&mut objects, exception);
        }
    });
    if exception {
        return Err(Error::JavaException);
    }
    outcome.recv().map_err(|_| Error::ObjectFreed)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::{ThreadPoolBuilder, prelude::*};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn empty() -> Arguments<'static, 'static> {
        Arguments {
            slots: std::array::from_fn(|_| Stored::Empty),
            scalars: [0; 4],
            samples: Default::default(),
        }
    }

    #[test]
    fn concurrent_reads_are_coalesced_and_writes_invalidate_every_alias() {
        let pool = ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let origin = std::thread::current().id();
        for _ in 0..8 {
            let reads = Arc::new(AtomicUsize::new(0));
            let state = Arc::new(AtomicUsize::new(0));
            drive(empty(), &pool, |reader| {
                let proxy = Proxy { reader, slot: 0 };
                let get = |slot| {
                    let reads = reads.clone();
                    let state = state.clone();
                    proxy.child(slot).read("state", vec![], move |_, _| {
                        assert_eq!(origin, std::thread::current().id());
                        assert!(serving());
                        reads.fetch_add(1, Ordering::Relaxed);
                        Ok(state.load(Ordering::Relaxed))
                    })
                };
                for epoch in 0..32 {
                    (0..128usize).into_par_iter().for_each(|index| {
                        assert_eq!(get(index % 2).unwrap(), epoch);
                    });
                    let state = state.clone();
                    proxy.write(move |_, _| {
                        assert_eq!(origin, std::thread::current().id());
                        state.store(epoch + 1, Ordering::Relaxed);
                        Ok(())
                    })?;
                }
                Ok(())
            })
            .unwrap();
            assert_eq!(reads.load(Ordering::Relaxed), 64);
            assert!(!serving());
        }
    }

    #[test]
    fn returning_writes_run_once_per_request_even_after_cached_reads() {
        let pool = ThreadPoolBuilder::new().num_threads(4).build().unwrap();
        let owner = std::thread::current().id();
        let state = Arc::new(AtomicUsize::new(0));
        drive(empty(), &pool, |reader| {
            let proxy = Proxy { reader, slot: 0 };
            let read = |slot| {
                let state = state.clone();
                proxy.child(slot).read("count", vec![], move |_, _| {
                    Ok(state.load(Ordering::Relaxed))
                })
            };
            assert_eq!(read(1)?, 0);
            let mut results = (0..128)
                .into_par_iter()
                .map(|_| {
                    let state = state.clone();
                    proxy.write(move |_, _| {
                        assert_eq!(owner, std::thread::current().id());
                        Ok(state.fetch_add(1, Ordering::Relaxed))
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            results.sort_unstable();
            assert_eq!(results, (0..128).collect::<Vec<_>>());
            assert_eq!(read(1)?, 128);
            let pending = state.clone();
            let failed = proxy.write::<bool>(move |_, _| {
                pending.store(129, Ordering::Relaxed);
                Err(Error::WrongObjectType)
            });
            assert!(matches!(failed, Err(Error::WrongObjectType)));
            assert_eq!(read(1)?, 129);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn a_pending_java_exception_stops_further_live_calls() {
        let pool = ThreadPoolBuilder::new().num_threads(2).build().unwrap();
        let result = drive(empty(), &pool, |reader| {
            let proxy = Proxy { reader, slot: 0 };
            assert!(matches!(
                proxy.write::<()>(|_, _| Err(Error::JavaException)),
                Err(Error::JavaException)
            ));
            proxy
                .write::<()>(|_, _| panic!("attempted a second JNI call with an exception pending"))
        });
        assert!(matches!(result, Err(Error::JavaException)));
        assert!(!serving());
    }
}
