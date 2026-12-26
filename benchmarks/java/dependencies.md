# Isolated Java dependency groups

The benchmark JVM is separate from the Minecraft launch. The classpath resolver uses exact coordinates, SHA-256 pins and reviewed dependency edges in [dependencies.json](dependencies.json). Each non-managed pin also records its repository. `minecraft` selects [Mojang's library repository](https://libraries.minecraft.net/), `central` selects [Maven Central](https://repo.maven.apache.org/maven2/) and `fabric` selects [Fabric Maven](https://maven.fabricmc.net/). A `managed` row references the existing game tool manifest and inherits its hash.

```sh
cargo fabric doctor --classpath benchmarks/java/dependencies.json --group jmh-registry
cargo fabric --offline doctor --classpath benchmarks/java/dependencies.json --group jmh-registry
```

These commands resolve one dependency closure, including all non-optional runtime dependencies, and print a platform classpath. Run the second command after the cache is warm. Build tools, benchmark artifacts and native classifiers in this file do not become mod dependencies. A machine compiling an ordinary mod needs no Maven installation or extra JVM arguments.

## Selection

| Group | Workload and closure |
| --- | --- |
| `registry` | Minecraft's fastutil, Eclipse Collections implementation and API, and JOL |
| `math`, `commands` | Minecraft's JOML and Brigadier respectively |
| `jmh` | JMH generator, core, Commons Math and jopt-simple |
| `jmh-registry` | Combined JMH and registry dependencies |
| `cache` | Caffeine, its annotations and JOL |
| `queues` | JCTools, Agrona, HdrHistogram and JOL |
| `memory` | Minecraft's Netty buffer and common libraries, Agrona and JOL |
| `bitmaps` | RoaringBitmap, fastutil and JOL |
| `bytecode` | ASM for comparison with standard JDK generation |
| `async-profiler` | Opt-in profiler in a separate diagnostic JVM |
| `jcstress` | Concurrency verifier, isolated jopt-simple and game-version JNA platform/runtime |
| `lwjgl-linux-x86_64`, `lwjgl-windows-x86_64`, `lwjgl-macos-x86_64`, `lwjgl-macos-aarch64` | Game-version LWJGL core and exactly one platform classifier |

## Compatibility and licensing

JMH and jcstress require separate processes. Running jcstress 0.16 with JMH's jopt-simple 5.0.4 raised `NoSuchMethodError` while printing help. The jcstress binary expects `OptionDescriptor.options()Ljava/util/Collection;`. From 4.8 onward the return descriptor is `Ljava/util/List;`. The jcstress closure pins the compatible 4.7 release. The CLI rejects the combined roots before downloading either graph.

Minecraft versions of fastutil, JOML, Netty, LWJGL, JNA and Brigadier take precedence for comparisons against Minecraft. The platform libraries are pinned to the corresponding game release and classifier. Choosing another version for a benchmark requires an isolated JVM and a fresh lock review. Native classifier acquisition on Linux verifies the content and dependency graph only. Load and run on each supported machine to test native compatibility.

Each row records the artifact license. Keep all diagnostic libraries on development classpaths. No nested-JAR packaging, relocation or shading is needed for isolated tests. Redistribution would require a separate review of the exact artifact, including bundled native components, license files, copyright attribution and any accompanying notices. A tool being usable in a diagnostic JVM does not imply that its internal JDK access or required VM options are acceptable in the game.
