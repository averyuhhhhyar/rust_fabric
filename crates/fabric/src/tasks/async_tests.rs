use super::*;
use std::{
    future::{pending, ready},
    pin::pin,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    task::{Context, Poll, Waker},
    thread,
    time::{Duration, Instant},
};

const DEADLINE: Duration = Duration::from_secs(8);

fn wait_for(mut complete: impl FnMut() -> bool) {
    let start = Instant::now();
    while !complete() {
        assert!(start.elapsed() < DEADLINE, "async queue deadline");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn cancellation_is_visible_before_subscription_and_before_the_first_poll() {
    let queue = BoundedTasks::<()>::new(1);
    let mut cx = Context::from_waker(Waker::noop());
    for when in 0..3 {
        let permit = queue.reserve().unwrap();
        if when == 0 {
            queue.cancel_all();
        }
        let mut waiting = pin!(permit.until_cancelled(pending()));
        if when == 2 {
            assert_eq!(waiting.as_mut().poll(&mut cx), Poll::Pending);
        }
        if when != 0 {
            queue.cancel_all();
        }
        assert_eq!(waiting.as_mut().poll(&mut cx), Poll::Ready(None));
    }
    assert_eq!(queue.pending(), 0);
}

#[test]
fn cancellation_racing_subscription_never_loses_the_wakeup() {
    let queue = BoundedTasks::<()>::new(1);
    thread::scope(|threads| {
        let (start, request) = mpsc::channel::<()>();
        let (done, ack) = mpsc::channel::<()>();
        let owner = &queue;
        threads.spawn(move || {
            while request.recv_timeout(DEADLINE).is_ok() {
                owner.cancel_all();
                if done.send(()).is_err() {
                    break;
                }
            }
        });
        let mut cx = Context::from_waker(Waker::noop());
        for _ in 0..512 {
            let permit = queue.reserve().unwrap();
            start.send(()).unwrap();
            let mut waiting = pin!(permit.until_cancelled(pending()));
            ack.recv_timeout(DEADLINE).unwrap();
            assert_eq!(waiting.as_mut().poll(&mut cx), Poll::Ready(None));
        }
    });
    assert_eq!(queue.pending(), 0);
}

#[test]
fn future_is_dropped_and_the_next_generation_can_deliver() {
    static DONE: Ready = Ready::new();
    struct DropNotice(mpsc::Sender<()>);
    impl Drop for DropNotice {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }
    let queue = BoundedTasks::new(1).notify(&DONE);
    let (started, start) = mpsc::channel();
    let (dropped, drop_notice) = mpsc::channel();
    queue
        .try_submit_async(async move {
            let _notice = DropNotice(dropped);
            started.send(thread::current().id()).unwrap();
            pending::<i32>().await
        })
        .unwrap();
    assert_ne!(
        start.recv_timeout(DEADLINE).unwrap(),
        thread::current().id()
    );
    assert_eq!(queue.try_submit_async(ready(1)), Err(Full));
    queue.cancel_all();
    drop_notice.recv_timeout(DEADLINE).unwrap();
    wait_for(|| queue.pending() == 0);
    assert!(!DONE.is_ready());
    queue
        .try_submit_async(async {
            tokio::task::yield_now().await;
            42
        })
        .unwrap();
    wait_for(|| DONE.is_ready());
    assert_eq!(queue.pending(), 1);
    assert_eq!(queue.try_submit_async(ready(2)), Err(Full));
    assert_eq!(queue.drain_ready().collect::<Vec<_>>(), [42]);
    assert!(!DONE.is_ready());
}

#[test]
fn cancellation_during_poll_suppresses_the_result_and_holds_capacity() {
    let queue = BoundedTasks::new(1);
    let (started, start) = mpsc::channel();
    let (release, released) = mpsc::channel();
    queue
        .try_submit_async(async move {
            started.send(()).unwrap();
            // Intentionally stall the current poll while the owner cancels.
            released.recv_timeout(DEADLINE).unwrap();
            42
        })
        .unwrap();
    start.recv_timeout(DEADLINE).unwrap();
    queue.cancel_all();
    assert_eq!(queue.try_submit_async(ready(7)), Err(Full));
    release.send(()).unwrap();
    wait_for(|| queue.pending() == 0);
    assert!(queue.drain_ready().next().is_none());
}

#[test]
fn simultaneous_senders_cannot_exceed_the_shared_capacity() {
    let queue = BoundedTasks::new(8);
    let accepted = AtomicUsize::new(0);
    thread::scope(|threads| {
        for _ in 0..8 {
            threads.spawn(|| {
                for _ in 0..64 {
                    if queue.try_submit_async(ready(1)).is_ok() {
                        accepted.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    assert_eq!(accepted.load(Ordering::Relaxed), 8);
    assert_eq!(queue.pending(), 8);
    wait_for(|| queue.state().ready.len() == 8);
    assert_eq!(queue.drain_ready().sum::<i32>(), 8);
    assert_eq!(queue.pending(), 0);
}

#[test]
fn panicking_payload_and_runtime_shutdown_release_the_permit() {
    struct BadPayload;
    impl Drop for BadPayload {
        fn drop(&mut self) {
            panic!("panic while dropping payload")
        }
    }
    let queue = BoundedTasks::<()>::new(1);
    queue
        .try_submit_async(async { std::panic::panic_any(BadPayload) })
        .unwrap();
    wait_for(|| queue.pending() == 0);

    // A current-thread runtime cannot poll this future without block_on.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    queue.reserve().unwrap().spawn(&runtime, pending());
    assert_eq!(queue.pending(), 1);
    drop(runtime);
    assert_eq!(queue.pending(), 0);
}

#[cfg(feature = "parallel")]
#[test]
fn rayon_and_tokio_share_admission_and_failed_delivery_keeps_the_tail() {
    static READY: Ready = Ready::new();
    let queue = BoundedTasks::new(2).notify(&READY);
    queue.try_submit_cpu(|| 1).unwrap();
    wait_for(|| READY.is_ready());
    queue.try_submit_async(ready(2)).unwrap();
    wait_for(|| queue.state().ready.len() == 2);
    assert_eq!(queue.try_submit_async(ready(3)), Err(Full));
    assert_eq!(queue.try_submit_cpu(|| 4), Err(Full));
    assert_eq!(queue.try_for_each_ready(Err), Err(1));
    assert!(READY.is_ready());
    assert_eq!(queue.pending(), 1);
    assert_eq!(queue.drain_ready().collect::<Vec<_>>(), [2]);
    assert!(!READY.is_ready());
}

#[test]
fn dropping_the_last_owner_cancels_a_parked_future() {
    struct Notice(mpsc::Sender<()>);
    impl Drop for Notice {
        fn drop(&mut self) {
            let _ = self.0.send(());
        }
    }
    let (dropped, ended) = mpsc::channel();
    let (started, begin) = mpsc::channel();
    let queue = BoundedTasks::new(1);
    queue
        .try_submit_async(async move {
            let _notice = Notice(dropped);
            started.send(()).unwrap();
            pending::<()>().await
        })
        .unwrap();
    begin.recv_timeout(DEADLINE).unwrap();
    drop(queue);
    ended.recv_timeout(DEADLINE).unwrap();
}
