use super::*;
use std::{
    future::{pending, ready},
    sync::{
        atomic::{AtomicI32, Ordering},
        mpsc,
    },
    thread,
    time::Instant,
};
use tokio::{
    runtime::{Builder, Runtime},
    sync::oneshot,
};

const DEADLINE: Duration = Duration::from_secs(5);

fn wait_for(mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < DEADLINE, "async listener deadline");
        thread::sleep(Duration::from_millis(1));
    }
}

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_time()
        .build()
        .unwrap()
}

fn policy(concurrency: usize, waiting: Waiting) -> Policy {
    Policy {
        concurrency,
        waiting,
        timeout: None,
    }
}

struct Request {
    number: usize,
    started: mpsc::Sender<usize>,
    wait: oneshot::Receiver<()>,
}

fn request(number: usize, started: &mpsc::Sender<usize>) -> (Request, oneshot::Sender<()>) {
    let (release, wait) = oneshot::channel();
    (
        Request {
            number,
            started: started.clone(),
            wait,
        },
        release,
    )
}

async fn block(input: Request) {
    input.started.send(input.number).unwrap();
    let _ = input.wait.await;
}

#[test]
fn saturation_tracks_every_slot_including_out_of_order_completion() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = runtime();
    let tasks = Subscription::new(
        runtime.handle().clone(),
        block,
        Busy::test_lane(&WORD),
        policy(2, Waiting::Skip),
    );
    let (started, rx) = mpsc::channel();
    let (first, one) = request(1, &started);
    let (second, two) = request(2, &started);
    tasks.submit(first);
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(1));
    assert_eq!(WORD.load(Ordering::Acquire), 0);
    tasks.submit(second);
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(2));
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    let (skipped, release) = request(3, &started);
    tasks.submit(skipped);
    assert!(release.send(()).is_err());
    two.send(()).unwrap();
    wait_for(|| WORD.load(Ordering::Acquire) == 0);
    let (third, three) = request(4, &started);
    tasks.submit(third);
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(4));
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    one.send(()).unwrap();
    wait_for(|| WORD.load(Ordering::Acquire) == 0);
    tasks.stop();
    wait_for(|| tasks.lock().running == 0);
    assert!(three.send(()).is_err());
    assert!(rx.try_recv().is_err());
}

#[test]
fn fifo_keeps_exactly_the_waiting_budget_and_latest_replaces_it() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = runtime();
    for (waiting, latest) in [(Waiting::Queue(2), false), (Waiting::Latest, true)] {
        let tasks = Subscription::new(
            runtime.handle().clone(),
            block,
            Busy::test_lane(&WORD),
            policy(1, waiting),
        );
        let (started, rx) = mpsc::channel();
        let (first, release) = request(0, &started);
        tasks.submit(first);
        assert_eq!(rx.recv_timeout(DEADLINE), Ok(0));
        for i in 1..=256 {
            let (next, ready) = request(i, &started);
            tasks.submit(next);
            let accepted = ready.send(()).is_ok();
            assert_eq!(accepted, latest || i <= 2);
            assert_eq!(WORD.load(Ordering::Acquire), i32::from(!latest && i >= 2));
        }
        assert_eq!(tasks.lock().waiting.len(), if latest { 1 } else { 2 });
        release.send(()).unwrap();
        wait_for(|| tasks.lock().running == 0);
        assert_eq!(WORD.load(Ordering::Acquire), 0);
        let deliveries = rx.try_iter().collect::<Vec<_>>();
        assert_eq!(deliveries, if latest { vec![256] } else { vec![1, 2] });
    }
}

#[test]
fn shutdown_before_first_poll_drops_queued_inputs_and_clears_the_gate() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = Builder::new_current_thread().build().unwrap();
    let tasks = Subscription::new(
        runtime.handle().clone(),
        block,
        Busy::test_lane(&WORD),
        policy(1, Waiting::Queue(1)),
    );
    let (started, rx) = mpsc::channel();
    let (first, one) = request(1, &started);
    let (second, two) = request(2, &started);
    tasks.submit(first);
    tasks.submit(second);
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    drop(runtime);
    assert_eq!(WORD.load(Ordering::Acquire), 0);
    assert_eq!(tasks.lock().running, 0);
    assert!(tasks.lock().waiting.is_empty());
    assert!(one.send(()).is_err() && two.send(()).is_err());
    assert!(rx.try_recv().is_err());
    // Tokio drops immediately when the handle has shut down.
    let (closed, release) = request(3, &started);
    tasks.submit(closed);
    assert_eq!(tasks.lock().running, 0);
    assert!(release.send(()).is_err());
}

#[test]
fn cancelling_an_unpolled_generation_keeps_new_work_and_frees_old_inputs() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = Builder::new_current_thread().enable_time().build().unwrap();
    let tasks = Subscription::new(
        runtime.handle().clone(),
        block,
        Busy::test_lane(&WORD),
        policy(1, Waiting::Queue(1)),
    );
    let (started, rx) = mpsc::channel();
    let (first, one) = request(1, &started);
    let (second, two) = request(2, &started);
    let (third, three) = request(3, &started);
    tasks.submit_for(11, first);
    tasks.submit_for(11, second);
    tasks.cancel_for(11);
    assert_eq!(WORD.load(Ordering::Acquire), 0);
    assert!(two.send(()).is_err());
    tasks.submit_for(11, third);
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    three.send(()).unwrap();
    runtime.block_on(async {
        tokio::time::timeout(DEADLINE, async {
            while tasks.lock().running != 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    });
    assert!(one.send(()).is_err());
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![3]);
    assert_eq!(WORD.load(Ordering::Acquire), 0);
}

#[test]
fn a_suspended_tick_cannot_restart_unscoped_work_after_client_stop() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = runtime();
    let tasks = Subscription::new(
        runtime.handle().clone(),
        block,
        Busy::test_lane(&WORD),
        policy(1, Waiting::Queue(1)),
    );
    let (started, rx) = mpsc::channel();
    let (running, first) = request(1, &started);
    let (queued, second) = request(2, &started);
    let (late, third) = request(3, &started);
    tasks.submit(running);
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(1));
    tasks.submit(queued);
    tasks.stop();
    wait_for(|| tasks.lock().running == 0);
    tasks.submit(late);
    assert!(first.send(()).is_err() && second.send(()).is_err());
    assert!(third.send(()).is_err());
    assert!(rx.try_recv().is_err());
    assert_eq!(WORD.load(Ordering::Acquire), 0);
}

#[test]
fn a_panicking_task_and_a_timeout_both_release_the_next_input() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    struct Poison;
    impl Drop for Poison {
        fn drop(&mut self) {
            panic!("event payload destructor")
        }
    }
    let runtime = runtime();
    let (started, rx) = mpsc::channel();
    let mut limits = policy(1, Waiting::Queue(2));
    limits.timeout = Some(Duration::from_millis(25));
    let tasks = Subscription::new(
        runtime.handle().clone(),
        move |number: i32| {
            let tx = started.clone();
            async move {
                tx.send(number).unwrap();
                match number {
                    1 => std::panic::panic_any(Poison),
                    2 => {
                        let _on_timeout = Poison;
                        pending::<()>().await;
                    }
                    _ => {}
                }
            }
        },
        Busy::test_lane(&WORD),
        limits,
    );
    for number in 1..=3 {
        tasks.submit(number);
    }
    wait_for(|| tasks.lock().running == 0);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![1, 2, 3]);
    assert_eq!(WORD.load(Ordering::Acquire), 0);
}

#[test]
fn concurrent_cancel_submit_and_completion_never_publish_a_stale_gate() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = runtime();
    let tasks = Subscription::new(
        runtime.handle().clone(),
        |()| ready(()),
        Busy::test_lane(&WORD),
        policy(3, Waiting::Queue(4)),
    );
    thread::scope(|scope| {
        for lane in 0..8 {
            let tasks = &tasks;
            scope.spawn(move || {
                for n in 0..1024 {
                    if (n + lane) % 17 == 0 {
                        tasks.cancel_for(11);
                    } else {
                        tasks.submit_for(11, ());
                    }
                    let state = tasks.lock();
                    assert!(state.running <= 3 && state.waiting.len() <= 4);
                    assert_eq!(WORD.load(Ordering::Acquire), i32::from(tasks.full(&state)));
                }
            });
        }
    });
    wait_for(|| tasks.lock().running == 0);
    assert!(tasks.lock().waiting.is_empty());
    assert_eq!(WORD.load(Ordering::Acquire), 0);
}

#[test]
fn cancelling_a_connection_preserves_other_running_and_queued_owners() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = runtime();
    let tasks = Subscription::new(
        runtime.handle().clone(),
        block,
        Busy::test_lane(&WORD),
        policy(2, Waiting::Queue(2)),
    );
    let (tx, rx) = mpsc::channel();
    let (first, one) = request(1, &tx);
    let (second, two) = request(2, &tx);
    let (third, three) = request(3, &tx);
    let (fourth, four) = request(4, &tx);
    tasks.submit_for(11, first);
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(1));
    tasks.submit_for(17, second);
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(2));
    tasks.submit_for(11, third);
    tasks.submit_for(17, fourth);
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    tasks.cancel_for(19);
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    tasks.cancel_for(11);
    assert_eq!(WORD.load(Ordering::Acquire), 0);
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(4));
    assert!(one.send(()).is_err() && three.send(()).is_err());
    two.send(()).unwrap();
    four.send(()).unwrap();
    wait_for(|| tasks.lock().running == 0);
    assert!(rx.try_recv().is_err());
}

#[test]
fn repeated_owner_replacement_does_not_accumulate_session_signals() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = runtime();
    let tasks = Subscription::new(
        runtime.handle().clone(),
        |()| ready(()),
        Busy::test_lane(&WORD),
        policy(2, Waiting::Queue(4)),
    );
    for owner in 1..=2048 {
        tasks.submit_for(owner, ());
        if owner % 3 == 0 {
            tasks.cancel_for(owner);
        }
        let state = tasks.lock();
        assert!(state.generations.len() <= 7);
        assert!(
            state
                .generations
                .iter()
                .all(|signal| !signal.cancelled.load(Ordering::Acquire))
        );
    }
    wait_for(|| tasks.lock().running == 0);
    tasks.submit_for(4096, ());
    wait_for(|| tasks.lock().running == 0);
    let state = tasks.lock();
    assert_eq!(state.generations.len(), 1);
    assert_eq!(state.generations[0].owner, 4096);
}

#[test]
fn a_retired_poll_finishes_before_the_new_session_can_use_its_slot() {
    static WORD: AtomicI32 = AtomicI32::new(0);
    let runtime = runtime();
    let (started, rx) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Arc::new(Mutex::new(wait));
    let tasks = Subscription::new(
        runtime.handle().clone(),
        move |input| {
            let started = started.clone();
            let wait = Arc::clone(&wait);
            async move {
                started.send(input).unwrap();
                if input == 1 {
                    // Simulate a poll that has begun and cannot be interrupted.
                    wait.lock().unwrap().recv_timeout(DEADLINE).unwrap();
                    pending::<()>().await;
                }
            }
        },
        Busy::test_lane(&WORD),
        policy(1, Waiting::Queue(1)),
    );
    tasks.submit_for(11, 1);
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(1));
    tasks.submit_for(11, 2);
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    tasks.cancel_for(11);
    assert_eq!(WORD.load(Ordering::Acquire), 0);
    tasks.submit_for(17, 3);
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    tasks.cancel_for(11);
    assert_eq!(WORD.load(Ordering::Acquire), 1);
    assert!(rx.try_recv().is_err());
    release.send(()).unwrap();
    assert_eq!(rx.recv_timeout(DEADLINE), Ok(3));
    wait_for(|| tasks.lock().running == 0);
    assert_eq!(WORD.load(Ordering::Acquire), 0);
    assert!(rx.try_recv().is_err());
}
