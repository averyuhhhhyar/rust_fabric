# Matching and remapping block states

The transform harness works on an immutable snapshot detached from the game. It measures the computation and required copies for either heap or native inputs. Minecraft must still validate and apply edits on its owning thread.

```sh
cargo fabric --offline native -p interop-fixture -F bench --out target/kernel-interop
python3 benchmarks/java/kernels.py --offline --profile gc --forks 1 \
  --library target/kernel-interop/linux-x86_64.bin \
  --out target/kernel-smoke --cases 16/50 17/1
python3 benchmarks/java/kernels.py --offline --profile jit --forks 1 --vector \
  --library target/kernel-interop/linux-x86_64.bin \
  --out target/kernel-vector --cases 16/50 17/1
```

Use the host-specific library and its receipt together. The second experiment opts into Java 25's incubating Vector API in a development JVM. The ordinary build and the scalar diagnostic do not need that module. For clean timing omit the profiling option and use whole rotations of six forks or twelve with `--vector`. Start with a fixed subset because the Cartesian product covers many separate experiments. Results are per snapshot, including all corresponding writes. Each JVM verifies the full matrix before comparing any subset.

Three kernels cover exact-state replacement, nullable remapping and compaction into ordered edit records. Raw states use signed 32-bit words. Remapping an absent or out-of-range state returns `-1`. The immutable mapping table also includes explicit skips. Compaction emits `[x, y, z, newId]` with X varying fastest, followed by Z and Y. Negative coordinates and a staggered 17 × 19 × 23 shape probe signed and tail behavior. Other cases use side lengths 16, 32, 48 and 64. The second selection number defines a target match fraction of 0, 1, 50 or 100 percent, rounded down to a whole number of cells. It controls the exact-state comparator. Remap still evaluates every cell.

- Heap inputs start and end as arrays. The Java baselines operate on those arrays. Rust receives one staged snapshot and returns only the written portion. Rust retains an immutable palette in native storage while Java uses its matching heap array.
- Native inputs are already present in working memory. Standard Java accesses them through a confined memory segment. Rust processes the borrowed ranges in place in one ordinary FFM call with separate input and output. No worker receives the pointers.
- The Java Vector API variant is optional and works on arrays. The explicit Rust implementation uses AVX2 when the executing CPU supports it. It sanitizes invalid indices before gathering and handles the remainder in scalar code. Unsupported hosts omit the AVX2 row. Standard JDK and scalar Rust compilation can still auto-vectorize. Do not infer instruction selection from source names.

The harness checks the output length and full contents, retained tail, guard words and input integrity against an independent three-loop oracle. Inspect the separate JIT and allocation diagnostics. The measured work excludes world reading, permission and selection validation, block entities, lighting, neighbors, networking and undo. A fast pure transform is insufficient to justify a change to end-to-end command behavior.

On the managed Linux x86-64 JDK 25, an initial masked gather still performed a range check on the entire index vector. The fixture redirects invalid lanes to index zero before gathering, then restores the missing result. With 16 preferred Java lanes and eight Rust AVX2 lanes the full matrix matched the scalar oracle. A separate release disassembly contained vector compares, bit-mask extraction and gathers. The short diagnostic runs establish correctness only.

## Timing qualification

Neither timing run qualified. The first measured six balanced forks at 16³ with 50% matches and 32³ with 1% matches. Disk activity peaked at 24.19% during a four-sample window. Five of the 216 timed rows overlapped a rejected window. One disk interval had an inconclusive counter.

The focused repeat kept the same immutable sources and native library, six forks, 170 ms of warmup and 220 ms of measurement per variant. It used only the 32³ workload at 1% matches. The mean disk busy time was 1.57%, but the peak reached 15.43% against the same 15% window limit. Five of 108 rows overlapped a rejected window. All disk counters were valid. Both complete timing sets remain excluded. Retain scalar production paths without a qualified consumer benchmark.
