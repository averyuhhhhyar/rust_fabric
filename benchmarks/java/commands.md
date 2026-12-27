# Brigadier dispatch experiments

The stock server command dispatcher owns literal parsing, redirects, access rules and completion ranges. This test uses the game-supplied Brigadier and a limited actor model. It measures dispatch overhead separately from the cost of changing a world.

```sh
cargo fabric --offline native -p interop-fixture -F bench --out target/command-interop
python3 benchmarks/java/run.py --offline --group commands \
  --source benchmarks/java/src/rustfabric/bench/Commands.java \
  --main rustfabric.bench.Commands --jvm-arg=-Xcheck:jni --profile gc --forks 1 \
  --out target/commands-gc --library target/command-interop/linux-x86_64.bin
```

For timing, remove the JNI and GC diagnostics, use `--balanced --forks 6` or a multiple of six and set a new output directory. The fixture builds 193 roots, including a representative subset used by the test. To use a real catalog, append `-- path/to/literals.txt`, one UTF-8 literal per line, in registration order. Save a digest of that file with the results. The test inputs follow the server convention of removing the first slash only.

| Group | Timed operations |
| --- | --- |
| boundary | Pre-separated Java literal and tail passed through JNI to a small Rust callback |
| brigadier | Parse and execute through the full tree, with a Java callback as a local lower bound |
| flags | Parse and execute through the same tree with the Rust Fabric flag and positional parser |
| suggest | Parse and complete unfinished strings, including a supplementary character, through JNI in both directions |
| points | Three signed integers parsed by the Rust cursor or Java Brigadier. Compare one Rust call per integer with one typed call per command |

The literal path decodes both strings, acquires the registry read lock, copies a command from a B-tree and releases the lock before calling it. The indexed alternative appends one stable slot per alias and decodes only the argument tail. A slot code of zero selects the original lookup. Both variants still enter native code once for execution. The test appends one command during a callback to verify that no read lock is held and earlier indices remain valid. Only the test adapter uses this encoding.

The `points` comparison covers valid input shared by the parsers. Brigadier's integer nodes have a different error surface, so the timings cannot by themselves justify replacing a raw WorldEdit handler. The synthetic command actor simulates same-thread and privilege checks. Real player contexts, platform-specific permission nodes, registry resolution, feedback text, suggestions from world state and command execution belong in server-level comparisons.

## Check the full catalog without timing

Build the host interop fixture with either `bench` or `vertices` enabled as above. Keep the native image and its matching `.txt` receipt together. With Brigadier already cached, on Linux x86-64 run

```sh
python3 benchmarks/java/run.py verify commands --offline \
  --library target/command-interop/linux-x86_64.bin --out target/check-commands
```

The verifier reads top-level literal arrays from WorldEdit's command table, expands aliases and saves `literals.txt` in the key order used by the server registry. Each root is exercised by name and slot, directly and through a redirect, with both permitted and denied actors. Additional cases check flag parsing, UTF-16 completion offsets, signed coordinates and late registration. A completion callback dispatches another command and throws. The original exception must reach Java, and the next command must succeed. Invalid native calls and recovery run on the original thread and a second JVM-created thread. Neither thread needs a game world.

For another catalog, pass `--catalog path/to/literals.txt` in the same format. Preserve the fixture's required roots, including `!` for the late-registration case. The runner checks the image receipt, JVM verification, checked JNI diagnostics, input digests and root count before writing `verified.json`. The command result model uses UTF-16 lengths, so equal-length literals can collide. Keep the live game comparisons for actual handler identity, command permissions, world changes and thread ownership.

## Paired results on the 193-root catalog

Six balanced JVMs on Linux x86-64 used managed Java 25, a portable release library, 350 ms of warmup and 450 ms of measurement per variant. The same JVM ran each pair. There was no profiler or checked JNI during timing. The catalog SHA-256 was `bfb6ad3020167aa49ce9440018c6de113b861e0f6d49d10a98aaf883e3e1cde2`. Source, catalog and native digests matched before and after the run. The disk was busy 1.48% across the timed samples with a 10.85% peak over four consecutive samples, under the 5% mean and 15% window limits. Cgroup full I/O pressure was 0.061%. All recorded disk deltas were valid.

Times are medians in nanoseconds per operation. Changes are the median of per-fork percentage changes with the 95% paired bootstrap interval. For the parsed Brigadier row the comparison uses `jni-name` directly as the denominator. The generic report also compares each variant with Java alone, which took 120.40 ns with a minimal callback. Tail values are medians of the p99 for **whole batches**, in microseconds, with 128 operations per batch or 48 for suggestions.

| Work | Name ns | Slot ns | Paired change % | Batch p99 µs, name → slot | Caller bytes per operation, both |
| --- | ---: | ---: | ---: | ---: | ---: |
| JNI boundary | 175.18 | 109.26 | −37.69 [−38.42, −36.73] | 29.56 → 17.57 | 16 |
| Brigadier parse and execution | 342.84 | 267.83 | −21.76 [−22.84, −21.10] | 54.92 → 41.63 | 1,568.5 |
| Flag handling | 425.74 | 346.94 | −18.10 [−19.00, −17.19] | 74.81 → 56.81 | 1,568.5 |
| Suggestions | 1,072.26 | 1,010.49 | −6.40 [−6.74, −5.08] | 66.57 → 62.97 | 3,136 |

A typed point callback took 253.70 ns versus 264.08 ns for three JNI entries, a paired change of −3.90% [−5.23, −2.91]. Its batch p99 was higher at 47.21 µs versus 44.45 µs. Both typed variants allocated 2,804 caller bytes per operation. The original raw parser took 340.90 ns and allocated 1,528 bytes. Retain the raw parser where its error messages, syntax and allocation behavior matter.

The slot saved roughly 60–80 ns inside these command adapters. It left caller allocation unchanged. Most editing commands do much more work after choosing the handler. A change to the actual registry or wire protocol needs a server comparison with real handlers, dispatcher reloads, permissions, redirects, alias and completion checks. These figures do not measure block writes or end-to-end WorldEdit latency.

## Adoption decision

The dedicated 32³ WorldEdit correctness run contained 28 primary commands and 32 setup commands. All 28 primary roots and 30 setup roots matched the 193-root catalog. The remaining two were vanilla `setblock`. All planned rows passed their result checks. For example, one `//replace` changed 32,768 blocks with one dispatch. Each repeated block operation occurs inside its handler.

For scale, applying the 75 ns difference between the parsed-dispatch medians to all 58 matching invocations gives about **4.35 µs across the entire script**, or 0.009% of one 50 ms tick. This extrapolation assumes every call behaves like the model. The correctness run had no warmup or independent timing, so it supplies command counts only. Keep the production literal lookup and prioritize the work inside the handler. Reconsider slots for workloads with sustained high dispatch rates if a real server comparison shows a material effect.
