# JNI and foreign memory transfers

These fixtures use an isolated release library and Java 25. The benchmark exports exist only with the `bench` feature of `interop-fixture`. They never enter user mods. The project's usual Rust toolchain and managed JDK suffice.

## Reproduce a comparison

Use the actual host platform in the exported binary name. Run each measurement on an otherwise idle machine.

```sh
cargo test -p interop-fixture -F bench
cargo fabric native -p interop-fixture -F bench --out target/bench-interop

measure_transfer() {
    python3 benchmarks/java/run.py \
        --source benchmarks/java/src/rustfabric/bench/Transfer.java \
        --main rustfabric.bench.Transfer \
        --library target/bench-interop/linux-x86_64.bin \
        --balanced "$@"
}

measure_transfer --out target/bench-calls --forks 10 \
    --warmup .15 --seconds .17 --capacity 16384 -- calls
for operation in read write round; do
    measure_transfer --out "target/bench-heap-$operation" --forks 8 -- heap "$operation" all
    measure_transfer --out "target/bench-native-$operation" --forks 10 -- native "$operation" all
done
```

Pass `--offline` to use the verified tool cache. A diagnostic invocation may include `--jvm-arg=-Xcheck:jni` or `--profile gc`. Keep diagnostics and timing in separate runs. For selected sizes, replace `all` with a space-separated list of byte counts. The full list spans 0 to 64 MiB. Large sizes need enough physical memory for several simultaneous buffers plus JVM and input validation.

## Verify transfers without timing

Build the release library as above. Run this check directly with the managed JDK so it records no timing samples.

```sh
jdk=$(cargo fabric --offline doctor --print java-home)
src=benchmarks/java/src/rustfabric/bench
classes=target/transfer-checks
mkdir -p "$classes"
"$jdk/bin/javac" -proc:none -Xlint:all -Werror -d "$classes" "$src/Meter.java" "$src/Transfer.java"
"$jdk/bin/java" -Xcheck:jni -Xmx512m --enable-native-access=ALL-UNNAMED \
    -Dbench.library=target/bench-interop/linux-x86_64.bin -cp "$classes" rustfabric.bench.Transfer verify
```

The check covers all nine routes, three operations and 24 payload sizes from zero through 64 MiB. The seven extra sizes straddle common word and page boundaries. After each operation the harness compares every output byte and the checksum with a Java model. It then resets the inputs and repeats the three operations in one batch. This catches an incorrect early write even when a later operation overwrites it. The native checks also reject invalid operation codes without changing the data, and reject allocations of negative size or one byte above the limit.

## Interpret the comparisons

- `calls` measures scalar arithmetic and dependent unaligned 8-byte reads. A scalar batch processes 256 dependent operations. Each per-operation variant calls once per operation, while `ffm-batch` calls once for the entire arithmetic chain. The Java control stays inside the VM. Only the wrapping scalar function and the fixed-width read use critical options. Each has bounded execution, no blocking, allocation, retained pointer or Java callback. Critical downcalls must never wrap arbitrary listeners, GPU work or bulk loops.
- `heap` starts and finishes on a Java byte array. JNI array-element access lets the VM choose a copy, while region calls use explicit copies to a reusable Rust buffer. FFM copies through a reusable confined native segment. The Java control operates directly on the heap. Copy directions match each operation.
- `native` starts and finishes in native memory. JNI uses a cached direct buffer view. FFM uses a confined arena, a shared arena accessed by one thread, or Rust-allocated storage borrowed for a confined lifetime. All views close before the Rust allocation is released. The Java control reads and writes a confined segment. This case excludes extraction from a Java array.

`read` mutates one input byte before summing unsigned bytes. `write` fills the output with a changing byte. `round` applies an in-place XOR with a changing operand. The two writing operations sample a changing result byte. Each implementation also passes three complete operations and a byte-for-byte comparison against an independent model before timing. Java heap and native variants have different starting conditions. Compare within a family.

The [measurement guide](README.md#run-a-generated-adapter-or-a-game-fixture) describes warmup, timing batches, allocation scope, tails and uncertainty. Divide the payload bytes by the time per operation to estimate useful bandwidth. Count both directions separately for physical traffic. JNI element pinning and VM-chosen copying cannot be inferred from elapsed time alone.

## Scalar results

On a Ryzen 5 9600X running Temurin 25.0.5.1 on Linux x86-64, the command above ran ten independent JVMs with rotated order. Each trial warmed up for 150 ms and measured for 170 ms per variant. Values are median nanoseconds per operation across forks, with 95% bootstrap intervals over those forks. All variants recorded 0.00 B/op on the calling platform thread at report precision.

| Arithmetic chain | ns/op | Dependent 8-byte read | ns/op |
| --- | ---: | --- | ---: |
| Java | 0.419 [0.417, 0.421] | Java heap view | 3.308 [3.291, 3.316] |
| JNI | 5.110 [5.091, 5.540] | Java native view | 2.972 [2.946, 2.982] |
| Ordinary FFM | 5.095 [5.091, 5.238] | Ordinary FFM | 6.196 [6.178, 6.218] |
| Critical FFM | 1.865 [1.741, 1.888] | Critical FFM, native | 3.353 [3.340, 3.375] |
| One ordinary FFM call per 256 steps | 0.286 [0.284, 0.288] | Critical FFM, heap | 3.604 [3.582, 3.611] |

Ordinary FFM arithmetic changed latency by −0.34% [−5.60%, +0.40%] relative to JNI in paired forks. The interval includes zero. A critical native read still cost 13.04% [12.73%, 14.01%] more than a Java read of the same native view. Keep isolated scalar work on its current side of the boundary. When a whole chain can move, benchmark that operation. Disassembly of this release showed four algebraically combined steps per loop iteration in Rust. These timings include that code generation, dependent work, and loop overhead. They do not predict frame time or the cost of a user callback.

The portable benchmark library was 996,408 bytes with SHA-256 `522592c48c602d4f6ee35434566bde00dda9c67209d7cde509b7b40e85105051`. Checked-JNI runs covered 199 variant rows across 44 cases, including empty buffers, odd sizes and 1 MiB payloads. The later untimed check covered 648 combinations through 64 MiB, 144 invalid operations and two invalid allocation lengths. It used a separate portable release library with SHA-256 `842fbbefe9fabcad004f319c3b156f0e202026240aa14a90d00d40864e6c004b` and a checked JVM. Sustained transfer performance still needs a separate trial.

### Interference controls

Builds and game launches paused during the comparison. One earlier attempt failed a dirty-page preflight. A subsequent attempt saw an impossible disk counter increase of 1,479 ms over 250 ms. We changed the monitor to mark impossible counters inconclusive, cross-check weighted I/O, read and write bytes and cgroup pressure, and keep both raw counters. The next attempt still failed the unchanged 15% one-second limit during an 11.25 MiB write burst. None of those attempts contributed timing results. The reported run staged measurement logs on a RAM filesystem and passed both the 5% mean and 15% one-second disk busy limits over 33.46 seconds. Mean disk busy was 1.61%, cgroup full I/O pressure was 0.14%, and no invalid samples occurred.

## Faults during ordered writes

```sh
jdk=$(cargo fabric --offline doctor --print java-home)
cargo fabric --offline native -p interop-fixture -F bench --out target/ordered-native
"$jdk/bin/javac" -Xlint:all -Werror -proc:none -d target/ordered-classes \
  benchmarks/java/src/rustfabric/bench/OrderedWrites.java
"$jdk/bin/java" --enable-native-access=ALL-UNNAMED \
  -Dbench.library=target/ordered-native/linux-x86_64.bin -cp target/ordered-classes \
  rustfabric.bench.OrderedWrites
```

Substitute the host native image for the Linux example. The check compares Java unaligned int and long stores with an ordinary Rust downcall writing a borrowed byte slice. The record has a gap, overlapping fields and a final backpatch. For all 16 starting offsets and all lengths from 0 to 32, the completed write count and every byte of the backing allocation must match Java. In particular a failed store leaves the successful prefix intact and prevents later stores. This primitive storage test cannot justify reordering callbacks, changing custom writers or skipping observable conversions.

## Block entity frames

[Clipboard reads](../../examples/worldedit/src/extent/clipboard.rs) call
`snapshot_with_entities`. [History writes](../../examples/worldedit/src/history.rs) call
`apply_entity_window` for prior states and tags. The [Java adapter](../../java/bridge/ServerBlockEntities.java.in)
frames each committed tag with its row and length. Its per-batch scratch is separate from
the framing stream. A full stream can release its backing array when both writer handles
are discarded. Partial streams still copy only the valid prefix. The
[Rust reader](../../crates/fabric/src/server/blocks/entities.rs) still copies the Java
array and validates the framed rows.

An isolated Linux x86-64 Java 25 interpreter check compared finalization before and after
`cc53430`. It used a stand-in encoder that wrote each compound in two parts. ThreadMXBean
covered the warm batch from opening to payload retrieval. The test checked every byte,
including row numbers across a 65,536-row window boundary. It exercised a failed encode,
a rejected write, nested capture and a later write to the previous scratch stream.

| Committed tags | Bytes per tag | Previous caller bytes | New caller bytes |
| ---: | ---: | ---: | ---: |
| 0 | 0 | 72 | 72 |
| 1 | 55 | 616 | 616 |
| 1 | 257 | 1,376 | 1,088 |
| 64 | 257 | 56,600 | 39,624 |
| 65 | 257 | 90,888 | 90,888 |

Capacity depends on the stream's growth history. The 65-tag case needed a final copy.
These are allocation controls only. Run `cargo fabric test -p commands-fixture --server`
and require `rf:server-entities-ok` for sparse, repeated and budget-limited operations.
Measure matching clipboard, paste and undo workloads with actual NBT before inferring a
game-thread benefit.

## Clipboard transfers

WorldEdit's [clipboard link](../../examples/worldedit/bridge/dev/rustfabric/worldedit/ClipboardLink.java)
downloads state IDs, optional biome slots, biome names and one byte array for
both block and entity records. The block-tag reader stops at the entity
boundary. Each entity root must fit its own declared length. An unsigned view
of [schematic palette slots](../../examples/worldedit/bridge/dev/rustfabric/worldedit/SchematicData.java)
stays local to decoding. Neither view is kept on a clipboard.

The following isolated caller-thread allocation checks used the Linux x86-64
release at `ef21f452` on managed Java 25 with checked JNI. They compare the
operations shown on the same prebuilt inputs. They exclude input construction,
the final clipboard, native allocations and network transport.

| Operation | Copying control | Current code |
| --- | ---: | ---: |
| Open a reader on the first 4 MiB of a mixed frame | 4,194,400 B | 80 B |
| Read 1,048,576 unsigned 16-bit palette indices | 4,194,320 B | 472 B |
| Deliver 3,901,495 bytes of block tags to an existing null sink | 3,901,512 B | 0 B |

The controls used `Arrays.copyOf`, an `int[]` filled with
`DataInputStream.readUnsignedShort()` and `TransferWriter.finish()` respectively.
The tag case wrote 65 copies of a block with a 60,000-character ASCII property.
The control retained its byte array. The other path used `writeTo` on the
same records. The palette test compared every index after reading. The small
view costs can vary with compilation. These figures say nothing about elapsed
paste time or the cost of encoding a complete schematic.

The [Rust transfer](../../examples/worldedit/src/extent/transfer.rs) validates
sparse indices and NBT before writing sorted records straight into the
destination slice. The JVM and native arrays have different vertical strides.
A watched clipboard can change orientation without resending the cells when
its generation, block revision and entity revision still match. A stale
generation fails. Setting the origin, editing a block or replacing the holder
still requires a full upload.

On Linux x86-64, run the targeted Rust tests and the release server suite
from the repository root. Use your workspace scheduler where available and
substitute the actual JAR path if Cargo redirects its target directory.

```sh
cargo test -p worldedit extent::transfer
cargo test -p worldedit local_session::order::clipboard
cargo fabric build -p worldedit --target linux-x86_64
cargo fabric test -p worldedit --jar target/fabric/worldedit-7.4.7-beta.1+rustfabric-linux-x86_64.jar --server
```

Check for `RF_TRANSFER_BOUNDS` and `RF_ORIENT` in a successful run. The tests
exercise nonzero offsets, mixed frames, invalid roots, slot 65,535, repeated
biome layers and a tagged chest after a transform. To compare mod behavior,
replay the same schematic and paste with matching block, biome, entity and
undo observations on each build.
