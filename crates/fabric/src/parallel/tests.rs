use super::*;
use std::{
    cell::Cell,
    hint::black_box,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

fn group() -> Arc<ParallelListeners<()>> {
    Arc::new(ParallelListeners {
        handlers: RwLock::default(),
    })
}

fn fire(listeners: &ParallelListeners<()>) {
    listeners.dispatch(|| Ok(Some(())), |_| Ok(())).unwrap();
}

#[test]
fn one_listener_is_an_inline_call() {
    let caller = thread::current().id();
    let ran = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&ran);
    let tasks = group();
    tasks.register(move |_| {
        assert_eq!(thread::current().id(), caller);
        seen.store(true, Ordering::Release);
    });
    assert!(matches!(*tasks.handlers.read().unwrap(), List::One(_)));
    fire(&tasks);
    assert!(ran.load(Ordering::Acquire));
}

#[test]
fn concurrent_tasks_join_and_worker_registration_waits_for_next_dispatch() {
    let tasks = group();
    let arrival = Arc::new((Mutex::new(0usize), Condvar::new()));
    let second = Arc::new(AtomicUsize::new(0));
    let parallel = workers().is_some_and(|p| p.current_num_threads() >= 2);
    for i in 0..2 {
        let arrival = Arc::clone(&arrival);
        let second = Arc::clone(&second);
        let weak = Arc::downgrade(&tasks);
        tasks.register(move |_| {
            if parallel {
                let (count, ready) = &*arrival;
                let mut arrived = count.lock().unwrap();
                *arrived += 1;
                ready.notify_all();
                let (_guard, timeout) = ready
                    .wait_timeout_while(arrived, Duration::from_secs(4), |n| *n < 2)
                    .unwrap();
                assert!(!timeout.timed_out(), "listeners did not overlap");
            }
            if i == 0 {
                let second = Arc::clone(&second);
                weak.upgrade().unwrap().register(move |_| {
                    second.fetch_add(1, Ordering::Relaxed);
                });
            }
        });
    }
    fire(&tasks);
    assert_eq!(second.load(Ordering::Relaxed), 0);
    fire(&tasks);
    assert_eq!(second.load(Ordering::Relaxed), 1);
}

#[test]
fn group_takes_one_snapshot_and_applies_ordered_results_on_caller() -> Result<()> {
    let listeners = ParallelListeners::<Vec<i32>, i32> {
        handlers: RwLock::default(),
    };
    let caller = thread::current().id();
    let captures = Cell::new(0);
    let capture = || {
        captures.set(captures.get() + 1);
        Ok(Some(vec![2, 4]))
    };
    listeners.dispatch(capture, |_| panic!("empty list"))?;
    listeners.register(move |v| v[1]);
    listeners.dispatch(capture, |results| {
        assert_eq!(results, [4]);
        assert_eq!(caller, thread::current().id());
        Ok(())
    })?;
    listeners.register(|v| v[0]);
    listeners.dispatch(|| Ok(None), |_| panic!("skipped snapshot"))?;
    listeners.dispatch(capture, |results| {
        assert_eq!(caller, thread::current().id());
        assert_eq!(results, [4, 2]);
        Ok(())
    })?;
    assert_eq!(captures.get(), 2);
    Ok(())
}

#[test]
fn worker_panic_propagates_to_the_dispatch_boundary() {
    let tasks = group();
    tasks.register(|_| {});
    tasks.register(|_| panic!("worker test"));
    assert!(catch_unwind(AssertUnwindSafe(|| fire(&tasks))).is_err());
}

fn median_ns(mut run: impl FnMut(), repetitions: usize) -> f64 {
    let mut samples = [0.0; 7];
    run();
    for sample in &mut samples {
        let start = Instant::now();
        for _ in 0..repetitions {
            run();
        }
        *sample = start.elapsed().as_nanos() as f64 / repetitions as f64;
    }
    samples.sort_by(f64::total_cmp);
    samples[3]
}

#[test]
#[ignore = "microbenchmark, run in release mode with --nocapture"]
fn compare_dispatch() {
    println!(
        "Rayon workers = {}",
        workers().unwrap().current_num_threads()
    );
    for (count, work, repetitions) in [
        (1, 0, 1_000_000),
        (10, 0, 5_000),
        (100, 0, 5_000),
        (1_000, 0, 2_000),
        (8, 200_000, 20),
    ] {
        let tasks = group();
        for seed in 0..count {
            tasks.register(move |_| {
                let mut value = black_box(seed as f64);
                for _ in 0..work {
                    value = value * 1.000001 + 0.125;
                }
                black_box(value);
            });
        }
        let handlers = tasks.handlers.read().unwrap().clone();
        let serial = median_ns(
            || {
                handlers
                    .call(|task| {
                        task(&());
                        Ok(())
                    })
                    .unwrap();
            },
            repetitions,
        );
        let parallel = median_ns(|| fire(&tasks), repetitions);
        println!("n={count:<4} inner={work:<6} serial={serial:.2} ns  parallel={parallel:.2} ns");
    }
}

#[test]
fn registration_racing_dispatch_preserves_a_complete_ordered_prefix() {
    use std::sync::Barrier;
    let listeners = Arc::new(ParallelListeners::<(), usize>::new());
    let start = Barrier::new(5);
    thread::scope(|scope| {
        scope.spawn(|| {
            start.wait();
            for id in 0..128 {
                listeners.register(move |_| id);
                thread::yield_now();
            }
        });
        for _ in 0..4 {
            scope.spawn(|| {
                start.wait();
                let mut previous = 0;
                for _ in 0..128 {
                    listeners
                        .dispatch(
                            || Ok(Some(())),
                            |calls| {
                                assert!(calls.len() >= previous);
                                assert!(calls.iter().copied().eq(0..calls.len()));
                                previous = calls.len();
                                Ok(())
                            },
                        )
                        .unwrap();
                }
            });
        }
    });
    listeners
        .dispatch(
            || Ok(Some(())),
            |calls| {
                assert_eq!(calls.len(), 128);
                Ok(())
            },
        )
        .unwrap();
}
