use crate::{Frame, World};
use std::sync::{Arc, OnceLock, RwLock};

/// The first listener needs no allocation or locking during dispatch. Take a
/// snapshot before calling any listener so registration from a callback is safe.
struct Callbacks<T: ?Sized> {
    first: OnceLock<Arc<T>>,
    others: OnceLock<RwLock<Arc<Vec<Arc<T>>>>>,
}

impl<T: ?Sized> Callbacks<T> {
    const fn new() -> Self {
        Self {
            first: OnceLock::new(),
            others: OnceLock::new(),
        }
    }

    fn add(&self, callback: Arc<T>) {
        if let Err(callback) = self.first.set(callback) {
            let mut list = self
                .others
                .get_or_init(RwLock::default)
                .write()
                .unwrap_or_else(|e| e.into_inner());
            Arc::make_mut(&mut list).push(callback);
        }
    }

    fn dispatch(&self, mut call: impl FnMut(&T)) {
        let Some(first) = self.first.get() else {
            return;
        };
        let others = self
            .others
            .get()
            .map(|lock| lock.read().unwrap_or_else(|e| e.into_inner()).clone());
        call(first);
        if let Some(others) = others {
            for callback in others.iter() {
                call(callback);
            }
        }
    }
}

type Render = dyn Fn(&Frame) + Send + Sync;
type Terrain = dyn Fn(&Frame, &World) + Send + Sync;
type Prepare = dyn Fn(&Frame) -> bool + Send + Sync;
static RENDER: Callbacks<Render> = Callbacks::new();
static TERRAIN: Callbacks<Terrain> = Callbacks::new();
static PREPARE: Callbacks<Prepare> = Callbacks::new();

#[doc(hidden)]
pub fn register(callback: impl Fn(&Frame) + Send + Sync + 'static) {
    RENDER.add(Arc::new(callback));
}
#[doc(hidden)]
pub fn register_world(callback: impl Fn(&Frame, &World) + Send + Sync + 'static) {
    TERRAIN.add(Arc::new(callback));
}
#[doc(hidden)]
pub fn register_prepare(callback: impl Fn(&Frame) -> bool + Send + Sync + 'static) {
    PREPARE.add(Arc::new(callback));
}

pub(crate) fn draw(frame: &Frame) {
    RENDER.dispatch(|cb| cb(frame));
}

pub(crate) fn world(frame: &Frame, terrain: &World) {
    TERRAIN.dispatch(|cb| cb(frame, terrain));
}

pub(crate) fn prepare(frame: &Frame) -> bool {
    let mut ready = PREPARE.first.get().is_some();
    PREPARE.dispatch(|cb| ready &= cb(frame));
    ready
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshots_do_not_hold_locks_or_visit_new_listeners() {
        let list = Callbacks::new();
        list.add(Arc::new(1));
        let mut visited = Vec::new();
        for _ in 0..3 {
            list.dispatch(|&item| {
                visited.push(item);
                if item == 1 {
                    list.add(Arc::new(2));
                }
            });
        }
        assert_eq!(visited, [1, 1, 2, 1, 2, 2]);
    }
}
