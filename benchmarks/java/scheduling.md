# Scheduling and worker queues

See [the production completion check](publication.md) for Java observation of Rust task and registration state.

## Cost of finishing a batch

```sh
cargo fabric --offline native -p interop-fixture -F bench --out target/scheduler-interop
python3 benchmarks/java/run.py --offline --out target/scheduler-smoke \
  --library target/scheduler-interop/linux-x86_64.bin \
  --source benchmarks/java/src/rustfabric/bench/Schedulers.java \
  --main rustfabric.bench.Schedulers --profile gc --forks 1
```

For isolated timing use a fresh output directory, omit the diagnostic profile and pass `--forks 30 --balanced`. Thirty forks balance groups of three, five and six alternatives. Use the runtime host library for the selected OS. The runner measures one batch per operation, with the batch size in the case name. A job transforms an integer and returns the result. The checksum preserves the job identity even if workers finish out of order.

- Direct, platform pool and virtual submissions perform identical Java work. The fixed pool has at most eight platform threads and a bounded input queue. The virtual executor accepts only one bounded batch at a time. A cancellation and capacity recovery check runs outside the timing. Completed Java jobs use `Future<Integer>`, which includes boxing.
- The Rust control and the production Rayon and Tokio queues each receive the whole batch in one ordinary Panama call. No job receives live Java state. The Rust harness enforces capacity and verifies that each result slot is unique. It checks readiness, briefly spins, then parks between observations until the bounded batch is complete. That waiting policy contributes to latency. A game listener should drain available work once and continue playing.
- The zero and 64-step cases include immediately-ready Tokio futures. Larger CPU jobs use Rayon. Separate Java-only cases measure one FFM call per job and a one-millisecond blocking wait. This sleep does not model networking, and it does not access Minecraft objects. None of these callbacks are marked critical.

Scheduling latency, queue throughput and frame time are different measurements. A slow production task that can overlap unrelated work may still help frame time. Keep synchronous decisions on the game thread even if a queue wins for independent inputs. Avoid another executor in front of a native worker unless a measured workload needs it.

## Queue topology

```sh
python3 benchmarks/java/run.py --offline --group queues \
  --source benchmarks/java/src/rustfabric/bench/Queues.java \
  --main rustfabric.bench.Queues --out target/queue-diagnostic \
  --profile gc --forks 1 --jvm-arg=-Dbench.queue.latency=true \
  -- serial 1x1 4x1 1x4 4x4
```

The bounded transport has 256 slots. Serial cases cover a pair, a burst and repeated empty and full probes. The threaded cases exercise supported producer and consumer topologies only. A semaphore gives the linked JDK queue the same cap as the array implementations. The dedicated latency pass adds an HdrHistogram to the same thread pools after the timed comparisons and records worker allocations in the `.latency` sidecar. Keep this diagnostic off for clean timing. Use 6 balanced forks for serial and 1×1, 4 for 4×1 and 1×4, and 3 for 4×4, with additional whole rotations for stronger uncertainty estimates.

Queue insertion alone does not represent a completed command. The user-visible result includes eligibility checks, extraction, scheduling and application on the game thread. A new Java queue would need to preserve the existing Rust task capacity until results are delivered or explicitly cancelled.
