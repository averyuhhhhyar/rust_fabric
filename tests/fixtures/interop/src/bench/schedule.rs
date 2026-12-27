//! Completion latency for bounded batches of owned work. The benchmark drains
//! until idle to time the result. A real tick handler takes ready results once.
use fabric::{
    __private::contain_unwind,
    tasks::{BoundedTasks, Ready},
};
use std::{
    thread,
    time::{Duration, Instant},
};

const CAPACITY: usize = 128;
const INLINE: i32 = 0;
const RAYON: i32 = 1;
const TOKIO: i32 = 2;
const FAILURE: i64 = -1;

static SIGNAL: Ready = Ready::new();
thread_local! {
    static WORK: BoundedTasks<(i32, u32)> = BoundedTasks::new(CAPACITY).notify(&SIGNAL);
}

fn step(seed: i32, slot: i32, iterations: i32) -> u32 {
    let mut state = seed.cast_unsigned().wrapping_add(slot.cast_unsigned());
    for _ in 0..iterations {
        state = state.rotate_left(7).wrapping_mul(31).wrapping_add(1);
    }
    state
}

fn checksum(slot: i32, result: u32) -> i64 {
    i64::from(slot + 1) * i64::from(result)
}

fn schedule(mode: i32, seed: i32, jobs: i32, iterations: i32) -> Option<i64> {
    if !(1..=128).contains(&jobs) || !(0..=4096).contains(&iterations) {
        return None;
    }
    if mode == INLINE {
        return Some(
            (0..jobs)
                .map(|slot| checksum(slot, step(seed, slot, iterations)))
                .sum(),
        );
    }
    let run = |queue: &BoundedTasks<(i32, u32)>| {
        if queue.pending() != 0 {
            return None;
        }
        for slot in 0..jobs {
            let work = move || (slot, step(seed, slot, iterations));
            match mode {
                RAYON => queue.try_submit_cpu(work),
                TOKIO => queue.try_submit_async(async move { work() }),
                _ => return None,
            }
            .ok()?;
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut remaining = jobs;
        let mut seen = 0_u128;
        let mut sum = 0;
        let mut idle = 0;
        while remaining > 0 {
            if !SIGNAL.is_ready() {
                if idle < 32 {
                    std::hint::spin_loop();
                    idle += 1;
                } else if Instant::now() >= deadline {
                    return None;
                } else {
                    thread::park_timeout(Duration::from_micros(10));
                }
                continue;
            }
            for (slot, result) in queue.drain_ready() {
                let bit = 1_u128 << slot;
                if seen & bit != 0 {
                    return None;
                }
                seen |= bit;
                sum += checksum(slot, result);
                remaining -= 1;
            }
        }
        (seen.count_ones() == jobs.cast_unsigned() && queue.pending() == 0).then_some(sum)
    };
    WORK.with(|queue| {
        let result = run(queue);
        if result.is_none() {
            queue.cancel_all();
        }
        result
    })
}

// SAFETY: private benchmark symbol with primitive arguments, called from a
// single JVM measurement thread. No task can borrow caller storage.
#[unsafe(no_mangle)]
pub extern "C" fn bench_schedule(mode: i32, seed: i32, jobs: i32, iterations: i32) -> i64 {
    contain_unwind(|| schedule(mode, seed, jobs, iterations))
        .flatten()
        .unwrap_or(FAILURE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_results_survive_batch_reuse_and_bad_inputs() {
        for (mode, count, iters) in [
            (-1, 1, 1),
            (RAYON, 0, 0),
            (RAYON, 129, 2),
            (TOKIO, 1, -1),
            (TOKIO, 1, 4097),
        ] {
            assert_eq!(bench_schedule(mode, 0, count, iters), FAILURE);
        }
        for count in [1, 16, 128] {
            for seed in [0, 42, i32::MAX, -1] {
                let expected = bench_schedule(INLINE, seed, count, 64);
                assert_ne!(expected, FAILURE);
                for mode in [TOKIO, RAYON] {
                    assert_eq!(bench_schedule(mode, seed, count, 64), expected);
                    assert!(!SIGNAL.is_ready());
                }
            }
        }
    }
}
