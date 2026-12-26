# Replay WorldEdit's own tests

The independent command probes in [the server suite](../README.md) cover observable behavior. This additional runner checks the upstream Java tests and their binary linkage. It uses the pinned [EngineHub WorldEdit revision](https://github.com/EngineHub/WorldEdit/tree/1139169747ba8c7ff164a0e1d4dd6556788eef63) for release `7.4.7-beta-01`. It never extracts source from a JAR.

## Run the three baselines

From the root, set `candidate` to a trusted Rust Fabric WorldEdit JAR. Use Python 3.11 or newer and Git. Cargo Fabric resolves its managed JDK and the pinned checkout supplies its own Gradle wrapper with a distribution digest. No system Java, Gradle or Maven installation is needed. Gradle resolves the revision's build dependencies on first use. Add `--offline` once the checkout, pinned release and all build dependencies are cached. Use `--source PATH` to reuse a clean checkout of that revision. Keep all outputs in new directories outside the source checkout.

```bash
suite=tests/worldedit-server
out=target/worldedit-replay
python3 "$suite/upstream.py" --out "$out/source"
python3 "$suite/upstream.py" --stock --out "$out/release"
python3 "$suite/upstream.py" --jar "$candidate" --out "$out/rust" \
    --bukkit-from "$out/source"
```

The source run executes all upstream Gradle test tasks. The Fabric JARs are checked with the same test bytecode. Each replay runs without the upstream project implementation classes on the runtime path. The runner places the original test classes first and checks JVM class origins for WorldEdit and Rust Fabric types. An unexpected implementation location fails the run. The official JAR is verified against its pinned SHA-512.

## Read the evidence

| Upstream module | Declarations | Cases | Source | Fabric JAR |
| --- | ---: | ---: | --- | --- |
| worldedit-core | 177 | 322 | Included | Included |
| worldedit-fabric | 6 | 6 | Included | Included |
| worldedit-bukkit | 4 | 4 | Included | Separate QA fixture only |

Counts include parameterized, dynamic and property tests. The runner fingerprints the sorted source declarations and Gradle's JUnit case names with their owning classes. Repeated names are counted with their original multiplicities. A duplicate replacing a different case fails even if the totals agree. Two cases in the same class sharing an identical display name remain indistinguishable in the XML. The source suite disables `BlockTransformExtentTest.testTransform` because it needs a platform. Leave that skip visible in the main JUnit counts. A separate JVM calls the original test setup and method using the upstream `BaseWorldEditTest` platform fixture. Its result is recorded separately under `platform_transform`. This validates the test against the supplied mock registry. It does not cover all directional block states in Minecraft.

Bukkit is a different host. Neither Fabric JAR contains a Bukkit implementation. `--bukkit-from` builds a separate Rust permission adapter with the dependency path from a prior source run. Its four cases exercise that test fixture. No Bukkit classes enter the candidate mod and those cases are never counted as Fabric JAR passes. Keep the source checkout and Gradle caches in place between these runs.

Inspect `tests.json` for executed cases, skipped cases, discovery failures, missing classes, implementation classes and the Gradle exit status. `signatures.json` inventories directly referenced types and erased members through javac's symbol model. This inventory helps locate missing adapters. Reflection and indirect runtime lookups can require additional types. The per-module `test/` directories retain XML reports, JVM class loading logs, compile and runtime paths and per-method symbol references. Keep these machine-specific files out of Git.

The runner fails for missing tests, unexpected skips, linkage and discovery errors, test assertion failures or failed platform replay. A JAR lacking core adapters can pass the Fabric permission tests while failing overall. The failure report preserves that distinction.
