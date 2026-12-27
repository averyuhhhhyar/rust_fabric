# Snapshot admission with a busy listener

Compare the same pending Tokio task before and after Java started checking the default listener's capacity. Both releases must start one future and release it on client stop. The event source is a Java test double. The adapter, native library and scheduler come from the packaged mod.

The current default and explicit `skip_if_busy()` both check admission early. Compare the default listener at the pinned pre-change commit with the default listener after the change. Both revisions must have the same selected API. The pinned revision uses `c39157aed4f8fe2f`. For a later API, use a pair that shares that API and differs only in admission behavior.

From a Linux x86-64 checkout with dependencies cached and several GiB free under `target`, run the untimed check first. Each build has a fresh source tree and a private Cargo target even if the caller already sets `CARGO_TARGET_DIR`. The two builds run sequentially. Each retains its commit ID, release JAR and receipt and removes only its own temporary build directory.

```bash
set -euo pipefail
mkdir -p target
pair=$(mktemp -d "$PWD/target/snapshot-inputs.XXXXXXXX")
baseline=abd81b1b1935b217e6c0b756617e73e405e796ea
candidate=$(git rev-parse HEAD)
git diff --exit-code "$baseline" "$candidate" -- crates/fabric-bindings/src/signatures.rs
build_snapshot_input() (
    revision=$1
    arm=$2
    scratch=$(mktemp -d "$pair/build.XXXXXXXX")
    trap 'rm -rf -- "$scratch"' EXIT
    git archive "$revision" | tar -x -C "$scratch"
    cd "$scratch"
    export CARGO_TARGET_DIR="$scratch/target" CARGO_NET_OFFLINE=true
    cargo test --locked --offline -p cargo-fabric checked_snapshot_filters -- --ignored --nocapture
    output="$CARGO_TARGET_DIR/fabric/samples-fixture-0.1.0-pending"
    cp "$output.jar" "$pair/$arm.jar"
    cp "$output.bindings.json" "$pair/$arm.bindings.json"
    printf '%s\n' "$revision" > "$pair/$arm.commit"
)
build_snapshot_input "$baseline" before
build_snapshot_input "$candidate" after
before="$pair/before.jar"
after="$pair/after.jar"
python3 benchmarks/events/snapshots/measure.py --baseline "$before" --candidate "$after" --smoke --out "$pair/check"
```

The driver checks both digests, client entrypoint, selected API, build options, guard and snapshot shape, and records the native library hashes. It rejects mismatched fingerprints even in smoke mode. Individual correctness logs from unrelated releases cannot serve as a benchmark pair.

Each release loads in its own class loader. A shuffled batch has 1,000 ticks and 0, 10, 100, 500 or 1,000 players present. The harness checks the count of inventory reads and field reads after every batch. While busy, the earlier build still reads one inventory per match. Early admission must skip all of those reads. Both libraries must report one started and one dropped future. The smoke test uses JNI checks and records no timing samples.

For measurements, run the following command on an idle host with a fresh output directory.

```sh
python3 benchmarks/events/snapshots/measure.py --baseline "$before" --candidate "$after" --out "$pair/trial"
```

The timed path uses the shared Java runner with eight balanced JVM forks. Retain the per-fork logs and `jars.json`. The transfer checks run inside the measured batches. Results apply only to an already saturated listener with a two-slot synthetic inventory and no task turnover. This comparison cannot establish the cost of an available slot, queue contention, general scheduler throughput, game FPS or native allocation rates.
