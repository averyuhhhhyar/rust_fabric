# Java bridge performance

This development directory works with the same JDK as `cargo fabric build`. Its classes and measurement dependencies stay outside mod JARs. See [the experiment inventory](inventory.md) for workloads, controls and decisions.

[JNI and foreign memory transfers](transfers.md) covers scalar and bulk workloads. [Chunk section reads](sections.md) compares the generated Java adapter with an ordinary loop in a dedicated Fabric GameTest server. [Inventory serialization](snapshots.md) tests an actual pair of generated serializers on the same inputs. [Native extraction](cache.md) checks concurrent publication and cache hits with verified, bounded transfers.

## Choose a workload

| Area | What the fixture verifies |
| --- | --- |
| [Member access](access.md) and [publication](publication.md) | Generated JVM descriptors, checked JNI field and method calls, visibility and worker delivery |
| [Selector shapes](shapes.md) | HotSpot and class generation with controlled match rates and independent predicates |
| [Registry identity](registry.md) and [primitive collections](collections.md) | Object identity, remapped IDs, dense and sparse membership, object graph size and reload behavior |
| [Command dispatch](commands.md) | Literal and stable route lookup, completion ranges, access checks, redirects and typed points |
| [Section kernels](kernels.md) | Scalar and optional vector replacement, nullable palette lookups, ordered compaction and copy cost |
| [Buffers](buffers.md) and [four-vertex packets](vertices.md) | Memory ownership, pooled and direct buffers, alignment, data layout, transforms and complete payload checks |
| [Queues and scheduling](scheduling.md) | Bounded admission, readiness, batching, shutdown and worker selection |
| [JVM diagnostics](diagnostics.md) and [compiler logs](jitwatch.md) | JFR recordings, native profiler samples, jcstress outcomes and JITWatch compilation records |

## Check without measuring

```sh
python3 benchmarks/java/run.py verify buffers --offline --out target/check-buffers
python3 benchmarks/java/run.py verify queues --offline --out target/check-queues
python3 benchmarks/java/run.py verify adapters --offline --out target/check-adapters
python3 benchmarks/java/jmh.py --offline --scopes --profile verify --out target/check-scopes
```

Choose a fresh directory for each run. Each command uses the managed JDK and a single locked dependency group. The three `run.py` commands compile Meter and the selected source, check completion in one JVM and write `verified.json` only after verifying the output and input digests. The scope check uses the JMH annotation processor and invokes its verifier directly. Check the exit code as well as `run.json` and `run.log`. The runner keeps a separate log for each process it starts. Verification does not launch Minecraft, load a mod, start a profiler or collect timing samples.

- `buffers` checks 96 JDK and Netty combinations across eight sizes, including zero. It checks confined and shared segment accessibility, closed scopes and composite release after interrupted setup. It skips the unsupported Agrona configuration.
- `queues` checks 24 serial operations and 17 supported producer and consumer combinations. Each concurrent case verifies one burst, including publication, cancelled completions and the final drain.
- `adapters` checks deterministic generation, class verification, loading and dispatch for javac, ASM and the JDK Class-File API at 0, 1, 255 and 1,024 cases.
- [Checked commands](commands.md#check-the-full-catalog-without-timing) use a host interop fixture and the current WorldEdit root catalog to check dispatch, reentry and JNI exception recovery.
- [Scoped transfers](scope.md) check volume reads, point reads and edits for 1, 17, 4,096 and 65,536 rows. See also the [block-entity window checks](collections.md#incoming-block-entity-rows).

## Plot results

```sh
python3 benchmarks/java/charts.py target/bench-control --out target/bench-control-charts
```

The chart writer reads `summary.json` from a Meter run. With `--out` it writes standalone SVG pages to a fresh directory and leaves the archived results untouched. Each case has its own latency scale. Whiskers show the bootstrap interval for median latency. The paired percentage has its own interval. Blue and orange indicate decreases and increases respectively when that interval excludes zero. Gray indicates the control or an uncertain comparison. Memory figures count bytes allocated on the calling thread.

## Inspect a packaged bridge

Run from the repository root. Pass the exact release JARs you want to inspect so older or development builds stay out of the report. This example uses Linux x86-64. Adjust the target and file name for your host and project version.

```sh
cargo fabric build -p hello-world --target linux-x86_64
jdk=$(cargo fabric doctor --print java-home)
"$jdk/bin/java" benchmarks/java/src/rustfabric/bench/Audit.java \
    target/fabric/hello-world-0.1.0-linux-x86_64.jar >target/hello-methods.tsv
```

The inspector reads class files through the [JDK 25 Class-File API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/classfile/package-summary.html). It does not initialize a mod, load Minecraft or extract native libraries. Each row describes a method and its JVM descriptor. Count each distinct class once per JAR when summing the repeated `bytes` column. `code` is the byte length of the method's instruction array. Abstract and native methods show zero.

The remaining columns flag code for closer inspection.

- `new`, `array` and `monitor` count allocation and synchronization sites, including synchronized declarations.
- `invokedynamic` covers bootstrap sites such as lambdas and string concatenation.
- `boxing` identifies primitive wrapper `valueOf` calls. `strings` includes `toString`, `getString` and `String.getBytes`.
- `reflect` detects lookup and reflection calls. `methodHandle` includes FFM handles. `native` marks JNI declarations.

These counts do not give invocation frequency, JIT allocation, thread contention or transition counts. Code may be cold, optimized away, or exercised indirectly through a library. Use profiles and forked timings to assess actual costs. The inspector expects trusted, locally generated JARs. It inspects top-level classes only.

## Provision a development classpath

```sh
cp=$(cargo fabric doctor --classpath benchmarks/java/dependencies.json --group jmh)
jdk=$(cargo fabric doctor --print java-home)
"$jdk/bin/java" -cp "$cp" org.openjdk.jmh.Main -h
cargo fabric --offline doctor --classpath benchmarks/java/dependencies.json --group jmh
```

Choose the [isolated dependency group](dependencies.md) for the workload. Run it online once before using `--offline`. The CLI prints the platform-separated classpath to standard output. Use each group in a separate benchmark JVM. Ordinary mod builds never request this lock and do not package these dependencies. No system JDK, Gradle or Maven is needed.

The version 1 [lock](dependencies.json) lists ordered group roots and exact `group:artifact:version[:classifier]` dependencies. Use `managed` for game or Fabric coordinates already pinned by the framework. For a `central`, `minecraft` or `fabric` JAR record a SHA-256 in lowercase hexadecimal. Resolve version constraints, parent dependency management and exclusions against the publisher's POM during lock review. Record the selected runtime closure as `requires`, including the processor's own dependencies for tools such as JMH. Check each license and run each affected group in a clean JVM before accepting an update. Test-only, optional and provided dependencies stay out unless explicitly required. The resolver rejects cycles, absent pins, conflicting versions, class collisions between JARs and implicit manifest classpaths. No online metadata resolution runs during a build.

License identifiers describe the development artifacts. Do not copy a benchmark dependency into a release JAR. Shipping one would require a separate review of existing game versions, class loading, redistribution terms and notices.

## Run a generated adapter or a game fixture

`Meter` is for integration workloads with an existing Java entrypoint. The default control publishes a primitive and a deliberately escaping array. Run it before interpreting small timings.

```sh
python3 benchmarks/java/run.py --out target/bench-control --balanced --forks 6
python3 benchmarks/java/test_report.py
```

The script runs `cargo fabric doctor --print java-home` and compiles a separate benchmark classpath. Use `--offline` to require the tool cache. For a fixture, supply `--source path/Test.java --main dev.example.Test` and repeat `--classpath` for individual directories and JARs. Use `--group registry` to load a single pinned dependency group. The `math` group suppresses the class-file diagnostic for type annotations in JOML’s version 46 inputs. Source warnings remain errors. The runner hashes file contents and directory contents including relative paths. It ignores implicit options from `CLASSPATH`, `JAVA_TOOL_OPTIONS`, `_JAVA_OPTIONS`, `JDK_JAVA_OPTIONS` and `JDK_JAVAC_OPTIONS`. Supply extra JVM options explicitly with `--jvm-arg=-Xmx1g`. Supply application arguments after `--`. Use `--library path` to set `bench.library` to a host library's absolute path and record the binary's size and digest. The process inherits your current directory. Keep the results directory local and use a fresh path for each experiment.

```java
import rustfabric.bench.Meter;

// In the fixture's main method after setup and result validation
Meter.compare("inventory/count", 256,
    new Meter.Variant("original", probe::originalBatch),
    new Meter.Variant("candidate", probe::candidateBatch));
```

A batch function takes an `int` and performs that many operations. It returns a `long` checksum derived from all outputs. Provide independent mutable fixtures with identical starting data in each fork. Verify complete results in separate tests. The runner compares first-batch checksums and counts before emitting a report. A checksum alone cannot prove equivalence. Mutate inputs or maintain state to prevent constant folding. Avoid artificial allocation sinks except when deliberately measuring escaping storage. Use `Meter.compareReset(caseName, batch, resetAction, variants...)` to restore mutable inputs before each variant, outside timing. Use `Meter.run(caseName, variantName, batch, work)` directly when a benchmark must impose its own ordering.

- `--warmup` and `--seconds` set the two durations in seconds per case and variant. The first batch, warmup and timed run are separate. The first batch can include lazy initialization. It excludes process startup.
- `Meter.compare` rotates order across JVM forks. For formal comparisons pass `--balanced` and use a multiple of every case's variant count. The report checks how often each variant occupied each position. For two paths, use an even number of forks. The baseline is the first variant in fork zero. Environment, build and run commands, input hashes, code size, build and elapsed time are in `run.json`.
- Timed latency includes two timer reads per batch. Increase the batch for very short operations and vary its size to establish sensitivity. `wall_ns_op` includes outer sampling work. Caller-thread bytes cover the timed loop. Process CPU includes compilation, GC and other threads. Heap and direct-buffer bytes are point samples after the trial. Use a retained-memory study for leaks.
- `fork-*.jsonl` holds every trial and an unbiased reservoir of whole-batch latency samples, up to `--capacity` entries. Output logs and diagnostics stay separate. Each trial records wall-clock milliseconds in `begin_ms` and `end_ms` outside its timer, so you can align a trial to external CPU, memory and storage observations. Latencies come from the monotonic clock. `summary.json` contains throughput, allocation, GC, CPU, latency, per-batch percentiles, absolute and relative paired changes, means, medians, standard deviations, ranges and 95% bootstrap intervals when at least five forks ran. The bootstrap uses 5,000 draws over independent forks. The number of timed operations never increases the reported trial count. At least 10,000 batch samples are needed for p99.9. Use a batch of one for operation tails.
- Use `--profile jit`, `gc`, `jfr` or `nmt` in separate diagnostic runs for HotSpot compilation logs, GC and safepoint logs, Flight Recorder or native memory tracking. The [Java 25 launcher options](https://docs.oracle.com/en/java/javase/25/docs/specs/man/java.html) apply only to the benchmark JVM. Avoid comparing profiler timings to clean runs. For noisy or shared call sites, run each variant in a fresh VM and confirm generated code and JIT behavior. Keep production settings for game comparisons.
