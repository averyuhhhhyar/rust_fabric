//! Tokio callbacks take only owned Rust data. A listener may have one pending
//! future, independent of how many times the game fires the event.
use fabric_runtime::jni::errors::Result;
use std::{
    io,
    pin::Pin,
    sync::{Arc, Mutex, OnceLock, PoisonError, TryLockError},
    task::{Context, Poll, Waker},
};
use tokio::{
    runtime::{Builder, Runtime},
    task::JoinHandle,
};

pub(crate) fn runtime() -> io::Result<&'static Runtime> {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime);
    }
    // Concurrent registration and first queue submission must not race
    // to create, then drop, a redundant runtime inside another executor.
    static START: Mutex<()> = Mutex::new(());
    let _startup = START.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime);
    }
    let runtime = Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("rust-fabric-async")
        .enable_all()
        .build()?;
    Ok(RUNTIME.get_or_init(|| runtime))
}

pub(crate) struct Task<F> {
    runtime: &'static Runtime,
    work: Arc<F>,
    capturing: Mutex<()>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    pending: Option<JoinHandle<()>>,
    cancelled: bool,
}

impl<F: Send + Sync + 'static> Task<F> {
    pub(crate) fn new(work: F) -> io::Result<Arc<Self>> {
        Ok(Arc::new(Self {
            runtime: runtime()?,
            work: Arc::new(work),
            capturing: Mutex::new(()),
            state: Mutex::default(),
        }))
    }

    pub(crate) fn run<I: Send + 'static, Fut: Future<Output = ()> + Send + 'static>(
        &self,
        snapshot: impl FnOnce() -> Result<Option<I>>,
    ) -> Result<()>
    where
        F: Fn(I) -> Fut,
    {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(handle) = state.pending.as_mut() {
            // Only check completion here. Tokio drives the future independently.
            let mut context = Context::from_waker(Waker::noop());
            let Poll::Ready(outcome) = Pin::new(handle).poll(&mut context) else {
                return Ok(());
            };
            state.pending = None;
            if let Err(failure) = outcome
                && failure.is_panic()
            {
                drop(state);
                std::panic::resume_unwind(failure.into_panic());
            }
        }
        // A snapshot can call Java and synchronously re-enter this event or
        // its shutdown hook. Never hold the shutdown lock across user code.
        let _capture = match self.capturing.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(()),
        };
        state.cancelled = false;
        drop(state);
        if let Some(input) = snapshot()? {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.cancelled {
                return Ok(());
            }
            let work = Arc::clone(&self.work);
            state.pending = Some(self.runtime.spawn(async move { work(input).await }));
        }
        Ok(())
    }

    pub(crate) fn cancel(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.cancelled = true;
        // Aborting is asynchronous. Keep the join handle until the task
        // actually finishes, otherwise a restart can overlap the old future.
        if let Some(handle) = state.pending.as_ref() {
            handle.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        time::Duration,
    };

    #[test]
    fn pending_future_skips_ticks_and_can_be_cancelled() {
        let (started, observed) = mpsc::channel();
        let finished = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&finished);
        let task = Task::new(move |value: usize| {
            let started = started.clone();
            let flag = Arc::clone(&flag);
            async move {
                tokio::time::sleep(Duration::from_millis(1)).await;
                started.send((std::thread::current().id(), value)).unwrap();
                std::future::pending::<()>().await;
                flag.store(true, Ordering::Release);
            }
        })
        .unwrap();
        task.run(|| Ok(Some(42))).unwrap();
        let (worker, value) = observed.recv_timeout(Duration::from_secs(4)).unwrap();
        assert_ne!(worker, std::thread::current().id());
        assert_eq!(value, 42);
        for _ in 0..100 {
            task.run(|| panic!("repeated capture while the future was pending"))
                .unwrap();
        }
        task.cancel();
        assert!(task.state.lock().unwrap().cancelled);
        assert!(!finished.load(Ordering::Acquire));
    }

    #[test]
    fn shutdown_during_capture_prevents_launch_and_allows_restart() -> Result<()> {
        let (started, observed) = mpsc::channel();
        let task = Task::new(move |value: usize| {
            let started = started.clone();
            async move { started.send(value).unwrap() }
        })
        .unwrap();
        task.run(|| {
            task.run(|| panic!("reentered capture"))?;
            task.cancel();
            Ok(Some(1))
        })?;
        assert!(task.state.lock().unwrap().pending.is_none());
        task.run(|| Ok(Some(2)))?;
        assert_eq!(observed.recv_timeout(Duration::from_secs(4)).unwrap(), 2);
        Ok(())
    }

    #[test]
    fn abort_during_a_poll_never_overlaps_a_restart() -> Result<()> {
        let (started, running) = mpsc::channel();
        let (finish, blocked) = mpsc::channel();
        let blocked = Arc::new(Mutex::new(blocked));
        let task = Task::new(move |value: i32| {
            let blocked = Arc::clone(&blocked);
            let started = started.clone();
            async move {
                started.send(value).unwrap();
                if value == 1 {
                    blocked
                        .lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap();
                }
            }
        })
        .unwrap();
        task.run(|| Ok(Some(1)))?;
        assert_eq!(running.recv_timeout(Duration::from_secs(5)).unwrap(), 1);
        task.cancel();
        for _ in 0..100 {
            task.run(|| panic!("captured while the old task was still polling"))?;
        }
        finish.send(()).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !task
            .state
            .lock()
            .unwrap()
            .pending
            .as_ref()
            .unwrap()
            .is_finished()
        {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        task.run(|| Ok(Some(2)))?;
        assert_eq!(running.recv_timeout(Duration::from_secs(5)).unwrap(), 2);
        Ok(())
    }
}
