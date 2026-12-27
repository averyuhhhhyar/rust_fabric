# JVM diagnostics

These scripts invoke the managed JDK and [isolated tool groups](dependencies.md) from the repository root. None of these JVM flags, processors or libraries are required in a packaged mod. Use a new output directory for each run and pass `--offline` after priming the exact dependency groups.

## Stress tests

```sh
python3 benchmarks/java/stress.py --mode sanity --out target/stress-check
python3 benchmarks/java/stress.py --mode quick --out target/stress-quick
```

The first command checks processing, launch and result collection. Increase the mode to `quick` or `default` for additional JVM configurations. Keep these runs separate from timings. The runner requires a generated test and a completed report for every source. Review the outcome tables in `report/index.html` and the execution log in each result directory.

- `ReflectionPublication` tests the volatile method-handle access modes used for generated field references. An ordinary write precedes publication. A reader observing the publication must see the initialized value.
- `SegmentPublication` writes native payload and flag words in separate cache lines. Release publishes, acquire observes through a read-only view, and the arbiter closes the arena after both actors complete.
- `SinglePermit` races two producers for a final slot and checks that one owner can release it. It models admission only. Async cancellation, executor shutdown and bounded completion need their own runtime tests.

These [jcstress](https://github.com/openjdk/jcstress) probes cover Java memory ordering. A clean run on one JVM and CPU does not establish correctness on other platforms or across a language boundary.

## Sample an isolated bridge

```sh
python3 benchmarks/java/run.py --out target/profile-control --profile jfr --forks 1
python3 benchmarks/java/run.py --out target/profile-wall --profile async-wall --forks 1
python3 benchmarks/java/run.py --out target/profile-alloc --profile async-alloc --forks 1
python3 benchmarks/java/run.py --out target/profile-cpu --profile async-cpu --forks 1
```

Add the same sources, classpath and inputs as in a measured run. The JDK profiler records Flight Recorder events. The optional [async-profiler modes](https://github.com/async-profiler/async-profiler/blob/master/docs/ProfilingModes.md) load a locked platform image in a new diagnostic JVM, collect a JFR recording per fork and remove the temporary agent at exit. A JAR digest mismatch, missing sample type or unreadable recording fails the run. The Maven artifact supplies Linux and macOS agents. Use the managed JDK's Flight Recorder on Windows. Wall time can include scheduled waits. Allocation samples do not sum to the retained heap.

```sh
jdk=$(cargo fabric doctor --print java-home)
"$jdk/bin/jfr" summary target/profile-control/fork-0.jfr
"$jdk/bin/jfr" print --events jdk.ExecutionSample target/profile-cpu/fork-0.jfr
```

Use `--profile gc` for pause and safepoint logs, `--profile nmt` for an end-of-process native-memory summary and `--profile jit` for compilation and inline logs. JVM Native Memory Tracking describes the VM's own allocation categories. Pair it with process RSS and native allocator counters to investigate Rust and driver memory. Use clean runs without diagnostics for throughput or latency claims.
