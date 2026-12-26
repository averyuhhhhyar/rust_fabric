# Java bridge performance

This development directory works with the same JDK as `cargo fabric build`. Its classes and measurement dependencies stay outside mod JARs. See [the experiment inventory](inventory.md) for workloads, controls and decisions.

## Inspect a packaged bridge

Run from the repository root with one or more generated JARs.

```sh
cargo fabric build -p hello-world
jdk=$(cargo fabric doctor --print java-home)
"$jdk/bin/java" benchmarks/java/src/rustfabric/bench/Audit.java \
    target/fabric/hello-world-*.jar >target/hello-methods.tsv
```

The inspector reads class files through the [JDK 25 Class-File API](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/classfile/package-summary.html). It does not initialize a mod, load Minecraft or extract native libraries. Each row describes a method and its JVM descriptor. Count each distinct class once per JAR when summing the repeated `bytes` column. `code` is the byte length of the method's instruction array. Abstract and native methods show zero.

The remaining columns flag code for closer inspection.

- `new`, `array` and `monitor` count allocation and synchronization sites, including synchronized declarations.
- `invokedynamic` covers bootstrap sites such as lambdas and string concatenation.
- `boxing` identifies primitive wrapper `valueOf` calls. `strings` includes `toString`, `getString` and `String.getBytes`.
- `reflect` detects lookup and reflection calls. `methodHandle` includes FFM handles. `native` marks JNI declarations.

These counts do not give invocation frequency, JIT allocation, thread contention or transition counts. Code may be cold, optimized away, or exercised indirectly through a library. Use profiles and forked timings to assess actual costs. The inspector expects trusted, locally generated JARs. It inspects top-level classes only.
