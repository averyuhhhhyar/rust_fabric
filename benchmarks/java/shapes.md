# Compiled selector experiments

Use the real generated event harness to test a mod. The experiments below isolate one Java decision and exercise many combinations without depending on a world. Record the distribution, the selected variant, startup and any compilation diagnostics separately from player-facing performance.

## Java predicate shapes

```sh
python3 benchmarks/java/shapes.py --out target/selector-diagnostic --offline \
  --profile jit --forks 1 --counts 0 1 32 256 1024 --rates 0 1 50 100
python3 benchmarks/java/shapes.py --out target/selector-lookup --offline \
  --counts 32 256 --rates 10 90 --density sparse --forks 6
```

The generator maps a read-only integer ID to a listener ordinal or `-1`. The six implementations use a linear chain, helpers split every 32 IDs, a balanced tree with leaves of at most four, a generated switch, binary search and a dense array. The split size and leaf sizes are experimental. A selector can share a lookup before entering Rust only when it observes the same captured values as every affected callback. Mutable decisions with continuation rules need ordered evaluation. Never sort or combine live callbacks on the basis of this integer test.

Each generated class has a direct loop around its own static selector. After comparing results at every ID from -1 to 16,385 and both integer extrema, the harness checks all 10,000 shuffled queries in each case. Positive hit rates exclude zero-listener cases. Dense keys occupy the first contiguous positive integers. Sparse keys sample the same 16,384-ID universe. Missing queries use the remaining IDs in that universe. A zero-listener control can fold to a constant. It is useful for code inspection but cannot establish the cost of an actual subscription.

Inspect the generated files under `sources/`, measured fork JSONL and reports under `results/`, per-method bytecode in `methods.tsv` and class sizes in `sizes.json`. The recorded table size counts persistent array contents only. It excludes headers, class metadata and temporary construction arrays. Compare diagnostic JVM compilation and inlining logs separately. Different code size and class-load order can affect JIT decisions, especially in a process compiling the whole matrix.

## Generated class sizes

The verified Java 25 diagnostic sweep compiled 144 selector classes. All 1,332 comparison rows completed. The following sizes in bytes describe the 1,024-key sparse case. The largest method column includes class initialization.

| Shape | Selector | Largest method | Class file | Retained table contents |
| --- | ---: | ---: | ---: | ---: |
| Linear | 11,126 | 11,126 | 16,798 | 0 |
| Helpers of 32 | 386 | 386 | 19,514 | 0 |
| Balanced | 13,420 | 13,420 | 21,399 | 0 |
| Switch | 12,168 | 12,168 | 17,855 | 0 |
| Binary search | 18 | 8,061 | 8,779 | 4,096 |
| Dense table | 22 | 8,096 | 8,835 | 65,504 |

The split implementation reduced the largest individual method at the cost of a larger class file. The two compact lookup methods moved most bytecode to initialization, and the dense variant retained almost 16 times more data than binary search. Avoid choosing an inlining or lookup threshold from sizes alone. The selection sweep was a diagnostic run and provides no supported timing comparison.

## Emitting the JVM adapter

```sh
python3 benchmarks/java/run.py --offline --group bytecode \
  --source benchmarks/java/src/rustfabric/bench/AdapterGeneration.java \
  --main rustfabric.bench.AdapterGeneration --profile gc --forks 1 \
  --out target/adapter-emit -- build 0 4 256
```

Run `build`, `load` and `call` separately with a fresh output path each time. Use multiples of three balanced JVM forks for timing. The test generates a typed integer dispatch method with managed javac, ASM and Java's Class-File API. It checks two emissions for deterministic bytes, runs the standard class verifier and executes every case and both out-of-range boundaries against a scalar oracle. Build mode emits complete in-memory class files. Load mode defines an identical class in a fresh loader and resolves the entry handle. Call mode invokes that exact handle for mixed IDs. Errors during linking or compilation fail the trial.

The diagnostic produced 51 comparison rows. At 256 cases the javac class was 4,080 bytes and each direct emitter produced 4,076 bytes. At 1,024 cases the sizes were 15,600 and 15,596 bytes respectively. This small size difference does not justify replacing the readable generator. The experiment does not validate direct bytecode injection into Mixin, source locations or source-level debugging. For production the generated source remains available for review. Use separate loading, JIT and build measurements before reconsidering complex direct emitters.
