# HelloWorld event transitions

The comparison runs the current [example](../../../examples/hello-world/src/lib.rs) and [its earlier listener](legacy.rs) with the same framework revision. The earlier callback reads the screen on each tick and holds a Rust flag. The builder tests the screen and detects opening in Java. Both print the same slots and counts in Rust.

## Reproduce in Minecraft

Run the managed setup and release build from the repository root. The baseline builder needs Python 3.11 or newer. It places a temporary crate under `target`, copies the workspace release profile and lockfile, and uses the host platform for the baseline JAR. Both JARs load the host library. The example commands assume Linux x86-64.

```sh
cargo fabric build -p hello-world
python3 benchmarks/events/inventory/build.py
cargo fabric --offline test -p hello-world --jar target/fabric/hello-world-0.1.0.jar --client --server
RUST_FABRIC_INVENTORY_BASELINE=1 cargo fabric --offline test -p hello-world --jar target/fabric/hello-world-baseline-0.1.0-linux-x86_64.jar --client
```

Use a separate run directory or save `target/fabric/loom/hello-world/tests/client/test.log` after each run. Compare the `Observed Fabric ticks` line. The single-player test opens the inventory twice, resizes the GUI while open, leaves the world, reconnects and opens it a third time. Each opening prints only the two nonempty slots. The CLI verifies exact output and the separate test mod checks each transition count.

Only the test mod instruments the generated Java methods. One event dispatch calls Rust once. A registration call initializes the publication view or reads a registration list. Reading that memory via Java's native-order VarHandle does not invoke Rust. A bulk inventory transfer means one call to the Java stack encoder. These counters exclude the initial native library load, initializer, ordinary JNI game getters and JVM internal calls. They do not measure frame time.

## Observed runs

Linux x86-64 with Minecraft 26.4.1 and the managed JDK 25 produced the following counts. Loading and reconnect ticks can vary between runs.

| Listener | Fabric end ticks | Native event dispatches | Cold registration calls | Bulk inventory transfers |
| --- | ---: | ---: | ---: | ---: |
| Unfiltered | 215 | 215 | 0 | 3 |
| Builder | 190 | 3 | 2 | 3 |

The four-platform builder JAR passed distribution validation and both dedicated-server tests. Only its Linux library ran here.
