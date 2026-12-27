//! Async-specific capabilities of an owned tick builder. Only this layer
//! knows the marker types. The runtime shares one scheduler implementation
//! for all capacities and policies, including dynamic timeouts.
use super::{Snapshot, SnapshotTick};
use crate::{
    asynchronous::{
        runtime,
        subscription::{Policy, Subscription, Waiting},
    },
    events::{client_local_at, eligibility::Busy, program::Program, session},
};
use std::{marker::PhantomData, rc::Rc, sync::Arc, time::Duration};

#[doc(hidden)]
pub struct Buffer<const N: usize>;
#[doc(hidden)]
pub struct Latest;

#[doc(hidden)]
pub trait Queue {
    const CAPACITY: Option<usize>;
    // Every finite queue can reject input before a snapshot is built.
    // Keep-latest must see new values even when its worker is busy.
    const ADMISSION: bool = Self::CAPACITY.is_some();
}

impl Queue for () {
    const CAPACITY: Option<usize> = Some(0);
}

impl<const N: usize> Queue for Buffer<N> {
    const CAPACITY: Option<usize> = Some(N);
}

impl Queue for Latest {
    const CAPACITY: Option<usize> = None;
}

#[doc(hidden)]
pub trait Timeout: Copy {
    fn duration(self) -> Option<Duration>;
}
impl Timeout for () {
    fn duration(self) -> Option<Duration> {
        None
    }
}
impl Timeout for Duration {
    fn duration(self) -> Option<Duration> {
        Some(self)
    }
}

impl<const ID: i32, P, S, Q, const D: bool, T: Timeout> SnapshotTick<ID, P, S, Q, 0, D, T> {
    /// Run at most N futures at a time for this registration. A cancelled
    /// future retains its slot until its current poll and destructor return.
    pub const fn max_concurrency<const N: usize>(self) -> SnapshotTick<ID, P, S, Q, N, D, T> {
        const { assert!(N > 0, "max_concurrency needs a positive limit") };
        SnapshotTick(PhantomData, self.1)
    }

    /// Run one future at a time. Combine with a queue for FIFO execution.
    ///
    /// ```compile_fail
    /// use fabric::{client::event::ClientTickEvents, event::filter::Player};
    /// let _ = ClientTickEvents::END_CLIENT_TICK.require_player()
    ///     .snapshot(Player::health()).ordered().max_concurrency::<2>();
    /// ```
    pub const fn ordered(self) -> SnapshotTick<ID, P, S, Q, 1, D, T> {
        self.max_concurrency::<1>()
    }
}

impl<const ID: i32, P, S, const N: usize, const D: bool, T: Timeout>
    SnapshotTick<ID, P, S, (), N, D, T>
{
    /// Skip while all running slots are occupied. For the first 1,024 listener
    /// slots, the generated adapter checks capacity before making a snapshot.
    pub const fn skip_if_busy(self) -> SnapshotTick<ID, P, S, Buffer<0>, N, D, T> {
        SnapshotTick(PhantomData, self.1)
    }

    /// Keep only the newest waiting value. The currently running futures
    /// continue. This policy always accepts the latest snapshot.
    pub const fn keep_latest(self) -> SnapshotTick<ID, P, S, Latest, N, D, T> {
        SnapshotTick(PhantomData, self.1)
    }

    /// Accept at most K additional snapshots in FIFO order. A full queue
    /// drops new input. More than one worker may finish out of order.
    ///
    /// Only one overflow policy can apply to a registration.
    ///
    /// ```compile_fail
    /// use fabric::{client::event::ClientTickEvents, event::filter::Player};
    /// let _ = ClientTickEvents::END_CLIENT_TICK.require_player()
    ///     .snapshot(Player::health()).queue::<2>().keep_latest();
    /// ```
    pub const fn queue<const K: usize>(self) -> SnapshotTick<ID, P, S, Buffer<K>, N, D, T> {
        const {
            assert!(
                K > 0,
                "queue requires positive capacity, or use skip_if_busy"
            )
        };
        SnapshotTick(PhantomData, self.1)
    }
}

impl<const ID: i32, P, S, Q, const N: usize, T: Timeout> SnapshotTick<ID, P, S, Q, N, false, T> {
    /// Discard queued input and request cooperative cancellation of running
    /// futures on a play disconnect. A later session can use the same listener.
    pub const fn cancel_on_disconnect(self) -> SnapshotTick<ID, P, S, Q, N, true, T> {
        SnapshotTick(PhantomData, self.1)
    }
}

impl<const ID: i32, P, S, Q, const N: usize, const D: bool> SnapshotTick<ID, P, S, Q, N, D> {
    /// Give each started future this amount of time. Waiting input does not
    /// use its timeout budget. The timer cannot interrupt a blocking poll.
    pub const fn timeout(self, timeout: Duration) -> SnapshotTick<ID, P, S, Q, N, D, Duration> {
        SnapshotTick(PhantomData, timeout)
    }
}

impl<const ID: i32, P: Program, S: Snapshot, Q: Queue, const N: usize, const D: bool, T: Timeout>
    SnapshotTick<ID, P, S, Q, N, D, T>
{
    /// Run a future on owned data. By default one future is allowed and new
    /// inputs are skipped while it is active, just like `skip_if_busy()`.
    /// Stopping the client cancels work.
    /// A panic in a poll runs the panic hook, releases its slot and leaves
    /// queued inputs available. It does not propagate to the next game tick.
    ///
    /// ```
    /// use fabric::{client::event::ClientTickEvents, event::filter::Player};
    /// ClientTickEvents::END_CLIENT_TICK.require_player().every::<5>()
    ///     .snapshot(Player::position())
    ///     .max_concurrency::<2>().queue::<4>().cancel_on_disconnect()
    ///     .timeout(std::time::Duration::from_secs(2))
    ///     .register_async(async |pos| { println!("{pos:?}"); }).unwrap();
    /// ```
    ///
    /// An async overflow policy cannot be applied to synchronous code.
    ///
    /// ```compile_fail
    /// use fabric::{client::event::ClientTickEvents, event::filter::Player};
    /// ClientTickEvents::END_CLIENT_TICK.require_player()
    ///     .snapshot(Player::health()).skip_if_busy()
    ///     .register_local(|_| Ok(()));
    /// ```
    ///
    /// The future can capture owned data. A borrowed client view cannot escape.
    ///
    /// ```compile_fail
    /// use fabric::{client::event::ClientTickEvents, event::filter::Player};
    /// ClientTickEvents::END_CLIENT_TICK.register_local(|client| {
    ///     let _ = ClientTickEvents::END_CLIENT_TICK.require_player()
    ///         .snapshot(Player::health()).register_async(move |_| async move {
    ///             let _ = client.player();
    ///         });
    ///     Ok(())
    /// });
    /// ```
    pub fn register_async<Fut: Future<Output = ()> + Send + 'static>(
        self,
        work: impl Fn(S::Output) -> Fut + Send + Sync + 'static,
    ) -> std::io::Result<()> {
        let runtime = runtime()?.handle().clone();
        let policy = Policy {
            concurrency: N.max(1),
            waiting: match Q::CAPACITY {
                None => Waiting::Latest,
                Some(0) => Waiting::Skip,
                Some(capacity) => Waiting::Queue(capacity),
            },
            timeout: self.1.duration(),
        };
        let key = if Q::ADMISSION {
            Self::key::<true>()
        } else {
            Self::key::<false>()
        };
        let tasks = client_local_at(key, |slot| {
            let tasks = Subscription::new(
                runtime,
                work,
                Busy::for_slot(ID, slot, Q::ADMISSION),
                policy,
            );
            let receiver = Arc::clone(&tasks);
            (
                Rc::new(move |args| {
                    if !D {
                        receiver.submit(S::read(&args.samples)?);
                    } else if let Some(owner) = session::active() {
                        receiver.submit_scoped(owner, S::read(&args.samples)?);
                    }
                    Ok(())
                }),
                tasks,
            )
        });
        if D {
            session::subscribe(move |owner| tasks.cancel_for(owner));
        } else {
            session::on_stop(move || tasks.stop());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{client::event::ClientTickEvents, event::filter::Player};
    use std::time::Duration;

    #[test]
    fn type_state_keeps_only_the_explicit_runtime_timeout() {
        let selected = ClientTickEvents::END_CLIENT_TICK
            .require_player()
            .every::<3>()
            .snapshot(Player::health())
            .queue::<7>()
            .max_concurrency::<3>()
            .cancel_on_disconnect();
        assert_eq!(std::mem::size_of_val(&selected), 0);
        let timed = selected.timeout(Duration::from_millis(1));
        assert_eq!(
            std::mem::size_of_val(&timed),
            std::mem::size_of::<Duration>()
        );
    }
}
