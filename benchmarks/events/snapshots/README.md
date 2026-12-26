# Snapshot admission with a busy listener

This compares two selected release builds of the samples fixture. One starts a pending Tokio task with the default policy. The other registers the same task with `skip_if_busy()`. Both start exactly one future and release it on client stop. The event source is a Java test double. The adapter, native library and scheduler come from the packaged mod.

Prepare both inputs from the same checkout and run the untimed check first.

```sh
cargo test -p cargo-fabric -- --ignored checked_snapshot_filters checked_async_admission --nocapture --test-threads=1
python3 benchmarks/events/snapshots/measure.py --smoke --out target/admission-check
```

Each release loads in its own class loader. A shuffled batch has 1,000 ticks and 0, 10, 100, 500 or 1,000 players present. The harness checks the count of inventory reads and field reads after every batch. While busy, the default path still reads one inventory per match. Early admission must skip all of those reads. Both libraries must report one started and one dropped future. The smoke test uses JNI checks and records no timing samples.

For measurements, run the following command on an idle host with a fresh output directory.

```sh
python3 benchmarks/events/snapshots/measure.py --out target/admission-trial
```

The timed path uses the shared Java runner with eight balanced JVM forks. Retain the per-fork logs and `jars.json`. The transfer checks run inside the measured batches. Results apply only to an already saturated listener with a two-slot synthetic inventory and no task turnover. This comparison cannot establish the cost of an available slot, queue contention, general scheduler throughput, game FPS or native allocation rates.
