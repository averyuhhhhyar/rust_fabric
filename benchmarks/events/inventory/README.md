# HelloWorld event transitions

The comparison runs the current [example](../../../examples/hello-world/src/lib.rs) and [its earlier listener](legacy.rs) with the same framework revision. The earlier callback reads the screen on each tick and holds a Rust flag. The builder tests the screen in Java. On entry, Java captures the selected slot data once before entering Rust. Both print the same slots and counts in Rust.

## Reproduce in Minecraft

Run the managed setup and release build from the repository root. The baseline builder needs Python 3.11 or newer. It places a temporary crate under `target`, copies the workspace release profile and lockfile, and uses the host platform for the baseline JAR. It reserves `target/inventory-control` for baseline artifacts and rejects workspace target or build directories that overlap this path. Both JARs load the host library. The example commands assume Linux x86-64.

```sh
cargo fabric build -p hello-world
python3 benchmarks/events/inventory/build.py
cargo fabric --offline test -p hello-world --jar target/fabric/hello-world-0.1.0.jar --client --server
RUST_FABRIC_INVENTORY_BASELINE=1 cargo fabric --offline test -p hello-world --jar target/inventory-control/fabric/hello-world-baseline-0.1.0-linux-x86_64.jar --client
```

Use a separate run directory or save `target/fabric/loom/hello-world/tests/client/test.log` after each run. Compare the `Observed Fabric ticks` line. The single-player test opens the inventory twice, resizes the GUI while open, leaves the world, reconnects and opens it a third time. The first two openings print a different diamond count and apple slot. The third prints only the heading for an empty inventory. The CLI verifies exact output. The test mod counts the interval from the first world closing through the second world becoming ready separately. Neither listener should transfer inventory data during that interval. Only the baseline should cross into Rust on those ticks.

Only the test mod instruments the generated Java methods. One event dispatch calls Rust once. A registration call initializes the publication view or reads a registration list. Reading that memory via Java's native-order VarHandle does not invoke Rust. A bulk inventory transfer means one call to the Java stack encoder. The last two counters measure calls to `Gui.screen()` and `Player.getInventory()` made while the Rust event dispatch is active. They exclude the Java predicate and the capture before dispatch. The test also checks whether the stack encoder ran inside the dispatch or before it. These counters omit library loading, initialization and JVM-internal operations. They measure call frequency only.

## Observed runs

The following two Linux x86-64 release builds used the same framework revision (`d9e092e`), Minecraft 26.4.1 and the managed JDK 25. Each ran in a fresh client test directory with `--renderer vulkan`. The sessions ran sequentially. Loading ticks vary, so compare dispatch counts against each listener's own tick count.

| Listener | Fabric end ticks | Native event dispatches | Cold registration calls | Inventory transfers | Screen reads during dispatch | Inventory reads during dispatch |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Unfiltered | 195 | 195 | 0 | 3 | 195 | 3 |
| Builder with snapshot | 212 | 3 | 2 | 3 | 0 | 0 |

Both clients printed three diamonds in slot 3 and an apple in slot 9. After a change while the screen was open, only the next opening printed five diamonds and the apple in slot 10. The third opening after reconnect printed only the header. Both sessions included 52 reconnect ticks. The unfiltered adapter dispatched all 52 and the builder dispatched none. Neither transferred an inventory during reconnect.

The builder delivered three openings and no idle, held-screen or resize callbacks. Its receipt retained the inventory filter and the display name and count fields. The baseline fetched the inventory during dispatch on each opening. The builder read it on the game thread before dispatch, so neither getter ran from Rust. Both transferred the selected slots three times. These counts do not establish a frame-time difference.

An earlier four-platform builder JAR passed distribution validation and both dedicated-server tests. Only its Linux library ran here.

## Isolate idle and held-screen dispatch

The microbenchmark loads the packaged JARs in independent class loaders. Both register their actual generated Fabric adapter and release Rust callback. A direct Java listener uses the same test doubles. The deterministic idle trace contains seven parts empty screen to one part unrelated screen on average. The held trace alternates between two inventory screen instances. The test opens a real fixture inventory between the timed cases and again afterwards. It verifies the exact Unicode output, one screen read per tick and zero timed inventory reads.

Use the same version, host target and release options for both inputs. The control uses its own Cargo target under `target/inventory-control` to prevent stale artifacts from crossing between builds. The harness checks the JAR digest, the selected API, the actual compilation profile, CPU mode and the single matching host library. Rebuild JARs that predate the compilation receipt. Keep the machine free of other games, benchmarks and builds. Choose a fresh output directory. Pass `--smoke` for a single short fork with `-Xcheck:jni`. Exclude that diagnostic run from timing comparisons.

```sh
cargo fabric build -p hello-world --target x86_64-unknown-linux-gnu
python3 benchmarks/events/inventory/build.py
python3 benchmarks/events/inventory/measure.py \
  target/inventory-control/fabric/hello-world-baseline-0.1.0-linux-x86_64.jar \
  target/fabric/hello-world-0.1.0-linux-x86_64.jar \
  --out target/inventory-trials
```

To compare host-tuned builds, use `cargo fabric build -p hello-world --native`, pass `--native` to both Python commands and replace each `-linux-x86_64.jar` suffix with `-native.jar`. The harness rejects a pair with different CPU modes or build options.

The [Java benchmark harness](../../java/README.md) rotates all six orders of the three listeners across six JVM forks. Each case receives 1.5 seconds of warmup and 2 seconds of measurement per fork. Each sample covers 1,024 ticks. Fork medians and paired percentage changes use the independent JVMs as their units. A 95% bootstrap interval across only six forks has limited precision. `jars.json` records input digests, sizes, selected bindings and build flags. `run.json` records the CPU, JDK, source hashes and complete commands. Keep the raw JSONL batches and generated report under `target`.

These timings include screen assignment, the listener call and a per-batch read-count assertion. They exclude game simulation, actual rendering, world I/O and printing the inventory on an opening. The direct Java listener gives a reference cost for this synthetic call site. The Java allocation meter observes allocations on the measuring thread only. It cannot determine Rust allocations or changes in overall game memory.

### Earlier release adapters before entry snapshots

On a Ryzen 5 9600X under Linux x86-64 with Temurin 25.0.5.1, the comparison at `8f0ea1a` gave the following medians. Brackets show 95% intervals across forks. The last two columns describe the entire batch of 1,024 events. The unfiltered runs had too few batches for a p99.9 estimate.

| Trace | Listener | ns per event | Process CPU ns per event | p99 batch µs | p99.9 batch µs |
| --- | --- | ---: | ---: | ---: | ---: |
| Idle | Unfiltered | 234.47 [233.04, 235.22] | 233.34 | 258.07 | — |
| Idle | Builder | 4.94 [4.22, 5.99] | 4.95 | 7.24 | 16.01 |
| Idle | Direct Java | 1.32 [0.89, 2.00] | 1.35 | 1.85 | 5.88 |
| Held | Unfiltered | 268.93 [268.46, 270.00] | 267.15 | 296.01 | — |
| Held | Builder | 6.44 [6.25, 6.71] | 6.46 | 8.92 | 18.60 |
| Held | Direct Java | 2.08 [1.40, 2.35] | 2.10 | 3.33 | 5.57 |

The paired reduction relative to the unfiltered Rust listener was 97.89% [97.45, 98.19] on idle ticks and 97.60% [97.51, 97.68] while held. Direct Java remained faster than the builder. The absolute difference between Rust approaches was under 0.3 µs per rejected event. At 20 ticks per second that amounts to about 5 µs per second for this one listener. No frame-rate effect was measured. All timed batches reported zero bytes of Java caller-thread allocations and zero collections.

The filtered adapter added Java class bytes, from 13,517 to 24,436. The Linux library shrank from 1,032,392 to 986,656 bytes and the compressed single-platform JAR from 429,924 to 421,230 bytes. The game counters above were collected separately from the timed runs, before an additional reentrancy check in the filtered adapter.
