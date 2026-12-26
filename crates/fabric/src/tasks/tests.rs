use super::*;
use std::{
    sync::{Barrier, mpsc},
    thread,
    time::{Duration, Instant},
};

const DEADLINE: Duration = Duration::from_secs(8);

fn wait_for(mut observed: impl FnMut() -> bool) {
    let start = Instant::now();
    while !observed() {
        assert!(start.elapsed() < DEADLINE, "worker deadline");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn completed_results_consume_capacity_until_detached_by_drain() {
    let queue = BoundedTasks::new(2);
    queue.reserve().unwrap().finish(1);
    queue.reserve().unwrap().finish(2);
    assert!(matches!(queue.reserve(), Err(Full)));
    assert_eq!(queue.pending(), 2);
    let ready = queue.drain_ready();
    assert_eq!(queue.pending(), 0);
    queue.reserve().unwrap().finish(3);
    assert_eq!(ready.collect::<Vec<_>>(), [1, 2]);
    assert_eq!(queue.drain_ready().collect::<Vec<_>>(), [3]);
    assert_eq!(BoundedTasks::<()>::new(0).try_submit_cpu(|| ()), Err(Full));
}

#[test]
fn pending_work_cannot_publish_after_cancellation_or_cross_generations() {
    let queue = BoundedTasks::new(2);
    let stale = queue.reserve().unwrap();
    queue.reserve().unwrap().finish(1);
    queue.cancel_all();
    assert!(!stale.active());
    assert_eq!(queue.pending(), 1);
    let current = queue.reserve().unwrap();
    assert!(current.active());
    assert!(matches!(queue.reserve(), Err(Full)));
    stale.finish(2);
    current.finish(3);
    assert_eq!(queue.drain_ready().collect::<Vec<_>>(), [3]);
    assert_eq!(queue.pending(), 0);
}

#[test]
fn a_running_job_finishes_off_thread_without_delivering_after_shutdown() {
    let (started, observed) = mpsc::channel();
    let (resume, blocked) = mpsc::channel();
    let queue = BoundedTasks::new(1);
    queue
        .try_submit_cpu(move || {
            started.send(thread::current().id()).unwrap();
            blocked.recv_timeout(DEADLINE).unwrap();
            42
        })
        .unwrap();
    assert_ne!(
        thread::current().id(),
        observed.recv_timeout(DEADLINE).unwrap()
    );
    queue.cancel_all();
    assert_eq!(queue.try_submit_cpu(|| 2), Err(Full));
    resume.send(()).unwrap();
    wait_for(|| queue.pending() == 0);
    assert_eq!(queue.drain_ready().count(), 0);
    queue.try_submit_cpu(|| 3).unwrap();
    wait_for(|| queue.drain_ready().next() == Some(3));
}

#[test]
fn concurrent_producers_never_exceed_capacity_or_duplicate_outputs() {
    let queue = BoundedTasks::new(17);
    let barrier = Barrier::new(8);
    let mut accepted = thread::scope(|scope| {
        let workers: Vec<_> = (0..8)
            .map(|worker| {
                let queue = &queue;
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    let mut accepted = Vec::new();
                    for n in 0..128 {
                        let value = worker * 128 + n;
                        if queue.try_submit_cpu(move || value).is_ok() {
                            accepted.push(value);
                        }
                    }
                    accepted
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(accepted.len(), 17);
    assert_eq!(queue.pending(), 17);
    let mut actual = Vec::new();
    wait_for(|| {
        actual.extend(queue.drain_ready());
        actual.len() == 17
    });
    accepted.sort_unstable();
    actual.sort_unstable();
    assert_eq!(accepted, actual);
    assert_eq!(queue.pending(), 0);
}

#[test]
fn panic_releases_capacity_and_the_pool_remains_usable() {
    let queue = BoundedTasks::new(1);
    queue
        .try_submit_cpu(|| panic!("deliberate task failure"))
        .unwrap();
    wait_for(|| queue.pending() == 0);
    queue.try_submit_cpu(|| 7).unwrap();
    wait_for(|| queue.drain_ready().next() == Some(7));
}

#[test]
fn panicking_payload_destructor_cannot_escape_the_detached_worker() {
    struct Failure(mpsc::Sender<()>);
    impl Drop for Failure {
        fn drop(&mut self) {
            self.0.send(()).unwrap();
            panic!("deliberate panic when the payload is dropped");
        }
    }
    let (dropped, observed) = mpsc::channel();
    let queue = BoundedTasks::new(1);
    queue
        .try_submit_cpu(move || std::panic::panic_any(Failure(dropped)))
        .unwrap();
    observed.recv_timeout(DEADLINE).unwrap();
    assert_eq!(queue.pending(), 0);
    queue.try_submit_cpu(|| 42).unwrap();
    wait_for(|| queue.drain_ready().next() == Some(42));
}

#[test]
fn cancellation_drops_results_after_unlocking() {
    struct Verify(Arc<Mutex<State<Verify>>>);
    impl Drop for Verify {
        fn drop(&mut self) {
            assert!(self.0.try_lock().is_ok());
        }
    }
    let queue = BoundedTasks::new(1);
    queue
        .reserve()
        .unwrap()
        .finish(Verify(Arc::clone(&queue.shared)));
    queue.cancel_all();
    let stale = queue.reserve().unwrap();
    queue.cancel_all();
    stale.finish(Verify(Arc::clone(&queue.shared)));
    assert_eq!(queue.pending(), 0);
}

#[test]
fn ready_signals_count_unique_sources_and_clear_on_cancel_drop_and_drain() {
    use crate::events::eligibility::ready_count;
    static A: Ready = Ready::new();
    static B: Ready = Ready::new();
    let one = BoundedTasks::new(3).notify(&A);
    let two = BoundedTasks::new(1).notify(&A);
    let other = BoundedTasks::new(1).notify(&B);
    let held = one.reserve().unwrap();
    assert!(!A.is_ready());
    one.reserve().unwrap().finish(1);
    one.reserve().unwrap().finish(2);
    assert!(A.is_ready());
    // Adding a listener after the first completion must not miss its wakeup.
    A.subscribe(254);
    A.subscribe(254);
    A.subscribe(253);
    B.subscribe(254);
    two.reserve().unwrap().finish(3);
    assert_eq!(ready_count(254), 1);
    assert_eq!(ready_count(253), 1);
    other.reserve().unwrap().finish(4);
    assert_eq!(ready_count(254), 2);
    assert_eq!(ready_count(253), 1);
    one.cancel_all();
    held.finish(5);
    assert_eq!(ready_count(254), 2);
    assert_eq!(two.drain_ready().collect::<Vec<_>>(), [3]);
    assert!(!A.is_ready());
    assert_eq!(ready_count(254), 1);
    assert_eq!(ready_count(253), 0);
    drop(other);
    assert!(!B.is_ready());
    assert_eq!(ready_count(254), 0);
}

#[test]
fn racing_ready_signals_recover_after_concurrent_drains_and_cancellation() {
    use crate::events::eligibility::ready_count;
    static ACTIVE: Ready = Ready::new();
    ACTIVE.subscribe(252);
    thread::scope(|scope| {
        for i in 0..8 {
            scope.spawn(move || {
                let queue = BoundedTasks::new(4).notify(&ACTIVE);
                for n in 0..1000 {
                    queue.reserve().unwrap().finish(n);
                    assert!(ACTIVE.is_ready());
                    assert_eq!(ready_count(252), 1);
                    if (n + i) % 2 == 0 {
                        assert_eq!(queue.drain_ready().next(), Some(n));
                    } else {
                        queue.cancel_all();
                    }
                }
            });
        }
    });
    assert!(!ACTIVE.is_ready());
    assert_eq!(ready_count(252), 0);
}

#[test]
fn failed_reply_does_not_discard_other_players_or_newer_completions() {
    static READY: Ready = Ready::new();
    let queue = BoundedTasks::new(2).notify(&READY);
    queue.reserve().unwrap().finish("Alice");
    queue.reserve().unwrap().finish("Bob");
    let result = queue.try_for_each_ready(|name| {
        assert_eq!(name, "Alice");
        assert_eq!(queue.pending(), 1);
        queue.reserve().unwrap().finish("Carol");
        assert!(matches!(queue.reserve(), Err(Full)));
        Err("reply failed")
    });
    assert_eq!(result, Err("reply failed"));
    assert!(READY.is_ready());
    let mut recipients = Vec::new();
    queue
        .try_for_each_ready(|name| {
            recipients.push(name);
            Ok::<_, ()>(())
        })
        .unwrap();
    assert_eq!(recipients, ["Bob", "Carol"]);
    assert_eq!(queue.pending(), 0);
    assert!(!READY.is_ready());
}

#[test]
fn delivery_panic_releases_the_batch_guard_and_leaves_the_rest_ready() {
    static READY: Ready = Ready::new();
    let queue = BoundedTasks::new(2).notify(&READY);
    queue.reserve().unwrap().finish(1);
    queue.reserve().unwrap().finish(2);
    let panic = std::panic::catch_unwind(|| {
        queue.try_for_each_ready::<()>(|value| panic!("failed to send {value}"))
    });
    assert!(panic.is_err());
    assert!(READY.is_ready());
    assert_eq!(queue.pending(), 1);
    queue
        .try_for_each_ready(|value| {
            assert_eq!(value, 2);
            assert!(!READY.is_ready());
            queue.reserve().unwrap().finish(3);
            Ok::<_, ()>(())
        })
        .unwrap();
    assert_eq!(queue.drain_ready().collect::<Vec<_>>(), [3]);
    assert!(!READY.is_ready());
}

#[test]
fn cancellation_or_reentrant_draining_ends_only_the_current_batch() {
    for cancel in [false, true] {
        let queue = BoundedTasks::new(3);
        queue.reserve().unwrap().finish(1);
        queue.reserve().unwrap().finish(2);
        queue
            .try_for_each_ready(|value| {
                assert_eq!(value, 1);
                queue.try_for_each_ready::<()>(|_| panic!("nested consumer"))?;
                thread::scope(|scope| {
                    scope.spawn(|| {
                        queue
                            .try_for_each_ready::<()>(|_| panic!("competing consumer"))
                            .unwrap();
                        if cancel {
                            queue.cancel_all();
                        } else {
                            assert_eq!(queue.drain_ready().collect::<Vec<_>>(), [2]);
                        }
                        queue.reserve().unwrap().finish(3);
                    });
                });
                Ok::<_, ()>(())
            })
            .unwrap();
        assert_eq!(queue.drain_ready().collect::<Vec<_>>(), [3]);
    }
}
