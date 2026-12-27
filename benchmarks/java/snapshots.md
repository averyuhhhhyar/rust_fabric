# Inventory serialization

The display-only bridge copies a slot count, presence bytes and, for each nonempty slot, a count and a UTF-8 name. Integers stay big endian. All paths return an independent byte array for the caller. They use the same projection and must preserve Java's replacement byte for an unpaired surrogate.

## Reproduce

Run from the workspace root. The ignored test produces the selected bridge and runs the inventory oracle. Use the actual fixture file name for the workspace version.

```sh
cargo test -p cargo-fabric checked_usage -- --ignored --nocapture

measure_inventory() {
    python3 benchmarks/java/run.py \
        --classpath target/fabric/usage-fixture-0.1.0-display-selected.jar \
        --classpath tests/fixtures/usage/java \
        --source benchmarks/java/src/rustfabric/bench/Snapshots.java \
        --main rustfabric.bench.Snapshots --jvm-arg=-Xmx512m --capacity 8192 "$@"
}

measure_inventory --profile gc --jvm-arg=-Xcheck:jni --forks 1 \
    --warmup .03 --seconds .05 --out target/snap-diagnostic
measure_inventory --balanced --forks 5 --warmup .2 --seconds .25 \
    --out target/snap-timing -- empty sparse full emoji
```

A complete run without trailing case names includes Latin text with diacritics, CJK, ill-formed UTF-16 and an outlier name over 16 KiB. The corpus rotates 32 inventories with 41 slots. The harness checks the entire encoded result of every variant for every input before measurement. Eight recent results remain reachable so callers cannot replace writing the bytes with computing only a checksum.

## Compare the same work

| Variant | What it measures |
| --- | --- |
| `streams` | Inlined stream loop, with a fresh 512-byte buffer and the JDK UTF-8 encoder |
| `reused-stream` | One small cached stream per calling thread, borrowed across nested reads |
| `scratch-jdk` | Private reusable array, big-endian writes, JDK UTF-8 and one final copy |
| `scratch-utf8` | Private reusable array with a Java implementation of UTF-8 writing into the destination |
| `packaged` | Actual generated method from the supplied mod JAR, called through a cached exact handle |

The stream control and the original packaged helper can compile differently. Use the actual packaged result for before-and-after comparisons. This experiment measures Java serialization on immutable mock items. It excludes Minecraft component rendering, JNI copying, Rust decoding and log output. A change in this table does not establish a frame-time improvement.

`InventoryChecks` separately covers empty and 4,096-slot inventories, nested component reads, exceptions during extraction, retained results, a 1 MiB name and 2,000 generated UTF-16 strings on four threads. These are isolated Java fixtures. Gameplay code must keep live inventory access on the owning thread.


## Compare two generated helpers

Keep the two display-only JARs in a separate input directory under the names `before.jar` and `after.jar`. The benchmark hashes that directory as an input. Exclude individual JARs from the parent classpath. The fixture opens two child class loaders against the same Java mock types. It verifies that each serializer came from its own loader, calls its private `stacks(Object)` through an exact handle and closes both loaders. This isolates serializer shape and keeps duplicate JNI library loading out of the experiment.

```sh
compare_inventory() {
    python3 benchmarks/java/run.py \
        --classpath target/snap-pair --classpath tests/fixtures/usage/java \
        --source benchmarks/java/src/rustfabric/bench/Snapshots.java \
        --main rustfabric.bench.Snapshots --jvm-arg=-Xmx512m --capacity 8192 "$@"
}

compare_inventory --profile gc --jvm-arg=-Xcheck:jni --forks 1 \
    --warmup .03 --seconds .05 --out target/pair-gc \
    -- compare target/snap-pair empty sparse full emoji accent cjk broken large
compare_inventory --balanced --forks 6 --warmup .2 --seconds .25 \
    --out target/pair-timing -- compare target/snap-pair empty sparse full emoji
```

The Java helper borrows scratch storage from a thread-local slot. The slot contains only a byte array. It is empty during an active encode, including callbacks that compute a display name. A nested snapshot gets separate scratch. The generated method copies the used prefix for its result, then restores scratch of at most 8 KiB in a `finally` block. Larger buffers fall out of scope. Tests inspect the retained capacity after normal growth, an oversized write, recursive reads and an exception.

## Short inventory names

When an inventory selection includes names, [GameData](../../java/bridge/GameData.java.in)
tries to write names up to 64 UTF-16 code units long into existing scratch. ASCII needs
one byte per unit. At the first non-ASCII unit, the writer continues from that position
if three bytes per remaining unit would fit. It commits the length and advances the
cursor only after encoding the entire name. Any surrogate, insufficient capacity or
longer name sends the whole string through the JDK UTF-8 encoder. That preserves
supplementary characters and the JDK replacement for malformed input. A mod selecting
both inventory and single-stack snapshots shares the writer. Stack-only selections
keep their original method.

A Linux x86-64 Java 25 interpreter check compared the selected template before and after
`a83acb0` with immutable fixture items. Each result escaped and was compared byte for byte
with the reference. ThreadMXBean counts cover a complete warm encode on the calling thread.
The [HelloWorld game test](../events/inventory/README.md) provided the slot changes. Its
published game runs predate the encoding change.

| 41-slot input | Previous caller bytes | Direct ASCII caller bytes |
| --- | ---: | ---: |
| Three diamonds in slot 3 and one apple in slot 9 | 168 | 120 |
| Five diamonds in slot 3 and one apple in slot 10 | 168 | 120 |
| Empty after reconnect | 88 | 88 |
| Distinct short labels from `item-0` through `item-40` | 1,680 | 696 |

The control saved 96 bytes across the three example openings. It excluded component
rendering, JNI copying and Rust. A late non-ASCII character can still add scanning work.
For a fresh comparison, build the display fixture at `a83acb0^` and `a83acb0` with the
same toolchain and features. Retain both receipts and verify the same selection and native
bytes. Use the paired helper above with each text pattern, then run
`cargo fabric test -p hello-world --client --server` to verify the actual screen transitions.

### Localized inventory names

A separate Linux x86-64 Java 25 interpreter check compared the display writer before
and after `ba228d0`. Each arm encoded 32 inventories of 41 slots per input pattern
from [Snapshots](src/rustfabric/bench/Snapshots.java). After warming every arm, the
harness repeated the pass in reverse order. A volatile reference kept each result
observable. The two passes gave identical caller allocation counts. A byte-for-byte
check against the stream encoder ran outside the ThreadMXBean counter reads.

| Input | Previous bytes per encode | Localized writer bytes per encode |
| --- | ---: | ---: |
| Accented | 3,293 | 771.5 |
| Japanese | 3,475.5 | 851.5 |
| ASCII | 736 | 736 |
| Supplementary characters | 3,808 | 3,808 |
| Unpaired surrogates | 2,920 | 2,920 |

The control excluded component rendering, native calls and Rust decoding. A late
surrogate can trigger a second scan. The display fixture's encoder class grew from
3,206 to 3,685 bytes. For a paired measurement, use `ba228d0^` and `ba228d0` in the
two-helper procedure above and include `accent cjk broken large` in the timed run.
Keep the allocation diagnostics separate from latency measurements.

## Allocation evidence

The following stream comparison predates direct ASCII writes.

On Linux x86-64 with Temurin 25.0.5.1 and the 512 MiB test heap, a separate checked-JNI run with GC logging compared the two packaged serializers. Measurements below are caller-thread bytes allocated per complete inventory in that single diagnostic fork. Each variant passed the byte oracle on all 32 inputs per pattern.

| Pattern | Previous streams | Bounded scratch |
| --- | ---: | ---: |
| Empty | 616 | 64 |
| Sparse | 901 | 293 |
| Full | 3,368 | 1,720 |
| Emoji | 5,456 | 3,808 |
| Diacritics | 4,941 | 3,293 |
| CJK | 5,123.5 | 3,475.5 |
| Unpaired surrogates | 4,568 | 2,920 |
| Over 16 KiB | 82,847 | 82,767 |

Oversized names still require large temporary arrays. The cache deliberately drops those. The generated display serializer grew from 1,631 to 2,697 class bytes. Its host JAR grew from 283,433 to 283,987 bytes. The API fingerprint stayed `f179dcad05622c71` and the paired JARs contained identical native library bytes. Empty selections omitted the serializer entirely. The scratch limit bounds retained capacity per active Java thread and mod. It does not bound the independently owned results held by an application.

An earlier five-variant run failed the workstation disk guard. Seven of its 100 timed intervals overlapped one-second windows above 15% disk busy. Mean disk busy was 1.54% during sampled intervals versus 0.55% over a six-second idle control. We observed 38.52 MiB physical writes and 0.16 MiB of writes charged to the isolated process session. Measurement logs were staged in RAM. Delayed writeback and short-lived processes limit attribution. We retained that run as a diagnostic and excluded its timings.

The first separate paired run also failed the guard. Four of 48 intervals overlapped a one-second burst at 23.9% disk busy. The monitoring windows showed 2.31% mean busy against 0.43% during the idle control. Physical writes reached 28.68 MiB against 0.22 MiB charged to the isolated session. We excluded its timings and kept the same criteria for a repeat.

## Paired serializer timing

The next six-fork run passed the same checks. Each variant ran for 0.20 seconds of warmup followed by 0.25 seconds of measurement on an AMD Ryzen 5 9600X, Linux x86-64 and Temurin 25.0.5.1. We rotated the order in each pair. Values are medians across independent JVM forks in nanoseconds per complete inventory. Brackets give the 95% bootstrap interval of the median paired percentage change. Each sampled batch processed 16 inventories.

| Pattern | Streams ns | Scratch ns | Change in time | P99 batch ns before → after |
| --- | ---: | ---: | ---: | ---: |
| Empty | 36.05 | 25.95 | −28.01% [−30.45, −26.21] | 931.0 → 571.5 |
| Sparse | 600.43 | 74.08 | −87.59% [−87.77, −85.96] | 11,742.5 → 1,788.5 |
| Full | 1,978.64 | 328.62 | −83.41% [−83.58, −81.31] | 40,277.0 → 8,010.0 |
| Emoji | 2,272.18 | 604.21 | −73.39% [−73.52, −73.26] | 44,920.5 → 11,993.5 |

The four caller-allocation medians matched the separate diagnostic. The physical disk was busy 1.09% during sampled windows versus 1.78% in the idle control. The benchmark cgroup spent 0.07% of measured time fully stalled on I/O versus 0.06% at idle. System-wide I/O pressure remained high in both periods, 35.68% during measurement and 53.51% at idle. No disk counter anomalies were recorded. This short experiment supports bounded scratch on this serializer and host. It does not measure game event latency or guarantee the same effect on other JVMs.

## Snapshot loader lifetime

```sh
python3 benchmarks/java/lifetime.py --offline \
  --jar target/fabric/usage-fixture-0.1.0-display-selected.jar --out target/display-lifetime
```

Use the selected release produced by the checked usage fixture. Each visit to the generated display encoder uses a fresh class loader on the same long-lived thread. A 1 MiB name forces scratch growth between two small encodes. The probe checks that the oversized buffer drops out, small scratch stays at most 8 KiB and each returned byte array survives the next encode and loader closure. It retains only the final output bytes while requesting collection, then checks the output again against an independent stream encoder. A failing weak-reference deadline requires investigation. Garbage collection and class unloading are implementation dependent.

Each cycle reports reachable probes after collection, class counts, heap and nonheap usage, direct buffer bytes and cumulative GC counters. Linux also reports process RSS and the high-water mark from procfs. Unavailable process measurements use `-1`. The GC log and Native Memory Tracking summary cover this diagnostic process, including the harness. The probe does not load native mod libraries, exercise JNI global references or estimate normal game frame times.

One managed JDK 25 diagnostic on Linux x86-64 completed eight cycles of eight loaders. All 256 weak references cleared and the JVM unloaded 64 classes. Each cycle kept eight independent outputs totaling 200 bytes. After the first cycle the sampled heap held 1,465,656 bytes. After the last it held 1,449,768 bytes. Peak process RSS reached 114,393,088 bytes. These are observations under explicit collection in a small test JVM.

## Decoding one stack

`ItemStack::snapshot()` and `Inventory::snapshot()` use the same wire format. A single stack has a slot count of one even when the stack is empty. The Rust reader checks that count and returns the one decoded slot directly. This removes the temporary inventory vector, shared slice and clone from the single-stack path. It still copies the Java byte array and owns any selected display name.

```sh
cargo test --locked -p fabric-bindings -F mc-26-4-1,parallel registry::tests
cargo test --locked -p cargo-fabric checked_usage -- --ignored --nocapture
cargo test --locked -p cargo-fabric checked_snapshot_filters -- --ignored --nocapture
```

The Rust checks compare a single stack against the same slot in a multi-slot inventory. They cover truncation at every byte, invalid UTF-8 and presence flags, trailing bytes and a name that outlives a change to the input. The managed JVM checks cover item-only stacks, durability and stackability, display-only inventory, full stack equality and event-entry inventory captures. Compare allocator counts separately from Java serialization or end-to-end timing.

An isolated Linux x86-64 diagnostic compiled the old and new decoder bodies side by side with Rust 1.100.1 and optimizations enabled. Each process repeated 4,096 decodes of the same payload and checked each result. We subtracted a control process that prepared the same inputs and expected result. A second control confirmed that the allocation profiler counted both an initial eight-byte allocation and 89 bytes of growth. Across three repetitions, direct decoding removed two allocations per stack. Requested bytes fell by 44 for identity and durability projections and by 96 with all fields selected. The all-fields case with a short Unicode name still allocated 32 bytes for that name. These counts exclude Java, JNI copying and callback delivery. This was an allocation check only.
