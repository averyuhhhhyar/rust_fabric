# Read the compiler log

```sh
python3 benchmarks/java/run.py --profile jit --forks 1 --out target/control-jit
python3 benchmarks/java/jitwatch.py --run target/control-jit --out target/control-jit-audit
```

The second command runs the [JITWatch 1.7.0 core](https://github.com/chriswhocodes/jitwatch/releases/tag/1.7.0) in a separate headless process. Only use trusted local captures. The parser resolves application classes. It checks the benchmark classes and JVM classpath against the receipt, then writes a per-fork TSV of completed compiler tasks. The columns distinguish compiler tier and OSR recompilation, Java bytecode size, native code emitted and the parser's duration in milliseconds. Review the parser log for missing classes or incomplete compilation records before using any counts. Keep the original XML and JVM output for uncommon traps, inline failures and deoptimization details.

The first use downloads only the host's upstream shaded bundle. The default directory is `diagnostics/jitwatch` under `RUST_FABRIC_HOME`, or `rust-fabric/diagnostics/jitwatch` under `XDG_CACHE_HOME` (default `~/.cache`). Pass `--cache PATH` to choose another private directory. The helper checks the published size and SHA-256 before use. Add `--offline` to reuse the verified cache. The upstream publisher provides Linux and Windows x86-64 and Apple Silicon images. Intel macOS can use the JDK inlining report directly. No UI starts and no code from JITWatch or its bundled JavaFX modules goes into a mod. The [core's BSD license](https://github.com/chriswhocodes/jitwatch/blob/1.7.0/LICENSE-BSD) and the notices of all bundled modules apply to anyone redistributing a diagnostic bundle.

The parser receipt records the completed row count, warning count, presence of an incomplete HotSpot fragment and the log digest. For example, online and offline reads of a Java 25 method-access capture both produced the same 68 completed rows. The parser also reported three warnings and a fragment at JVM exit. This confirms repeatable extraction of the finished tasks. The capture cannot establish the total number of compilations.
