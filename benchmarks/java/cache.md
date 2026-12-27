# Native extraction and cache reuse

The packaging step records the exact SHA-256 of the matching library for each platform. The generated loader dispatches on the operating system and architecture before touching the cache. The extraction test uses the actual `Library` record from a host-only release and an isolated cache root. The fixture passes a known digest to the record constructor so the measurement covers `extract()` alone. It excludes the packaged checksum lookup in `Library.open` and never calls `System.load`.

A cache hit verifies existing bytes. A miss verifies the bundled bytes while writing a private temporary file. Only a complete matching file can be renamed into its final location. The loader first requests atomic replacement in the same directory. On filesystems without atomic moves it retries using the platform replacement operation. A losing publisher accepts another process's result only after full verification. A failed verification leaves the final file untouched and removes its temporary file.

The user controls the cache root. Its default is the per-user `.cache/rust-fabric/natives` location. New directory levels use owner-only permissions on POSIX hosts. Previously created directories keep their existing permissions. Use a trusted private root. Snapshot checks and digest verification do not protect a writable path against an adversary replacing it between verification and loading. The loader rejects a symbolic link replacing a generated directory or uses a verified ordinary file in place of a linked leaf.

## Reproduce

```sh
cargo test -p cargo-fabric checked_usage -- --ignored --nocapture
cargo test -p cargo-fabric checked_jni -- --ignored --nocapture
```

For the low-heap check, use a fresh output directory.

```sh
jdk=$(cargo fabric --offline doctor --print java-home)
out=target/cache-lowheap
"$jdk/bin/javac" -proc:none -Xlint:all -Werror -d "$out" \
  tests/fixtures/usage/java/dev/rustfabric/usage/CacheChecks.java
"$jdk/bin/java" -Xmx32m -Xcheck:jni -cp "$out" dev.rustfabric.usage.CacheChecks \
  target/fabric/usage-fixture-0.1.0-empty-selected.jar "$out/check" large
```

Keep the two host-only release JARs and their receipts from the unchanged and changed implementation. Verify equivalent native bytes, selected calls, compiler policy and platform before generating the test inputs.

```sh
python3 benchmarks/java/cache_inputs.py --before "$baseline" --after "$candidate" \
  --out target/cache-pairs --mib 1 4 16
python3 benchmarks/java/run.py --offline --balanced --forks 6 --warmup .18 --seconds .22 \
  --source benchmarks/java/src/rustfabric/bench/NativeCache.java \
  --source tests/fixtures/usage/java/dev/rustfabric/usage/CacheChecks.java \
  --classpath target/cache-pairs \
  --main rustfabric.bench.NativeCache --out target/cache-results \
  -- target/cache-pairs/1MiB target/cache-pairs/4MiB target/cache-pairs/16MiB
```

The paired inputs preserve each real generated extractor class while replacing the payload with identical, deterministic, partially compressible bytes. Each hit measures validation of an existing cache file. A miss removes that file before extraction. The JVM, application classes and operating-system page cache are already warm. Timing covers extraction only. Game startup includes additional work. Report the backing filesystem and keep the low-heap correctness run and any GC profiling separate from normal timing.

## Verified behavior

The checked host JVM exercised eight simultaneous publishers against missing and corrupt caches, a valid cache hit, POSIX symlink replacement and redirection, unavailable resources, a digest mismatch and cleanup of temporary files. A separate low-heap process extracted a 64 MiB resource and validated a hit under `-Xmx32m`.

The portable Linux x86-64 release fixture contained the same native bytes and selected methods in both builds. Its generated `Library` class grew from 4,516 to 6,121 bytes. Compressed JAR size increased from 159,801 to 160,538 bytes. The extra 737 bytes provide bounded transfer storage, directory verification and publication checks. This Linux run gives no runtime coverage of Windows file sharing or macOS cache behavior.

In a separate Java 25 diagnostic fork with JNI checks, GC logging and a 256 MiB heap, validating the 16 MiB payload allocated 16,781,152 bytes on the calling thread with full reads and 39,288 bytes with streaming. A miss allocated 33,618,712 and 52,580 bytes respectively. These figures include JVM stream and filesystem wrappers. They exclude native allocations and do not measure the retained heap.

The first six paired JVMs ran under an exclusive lease with synthetic payloads in tmpfs. The predeclared disk guard rejected the entire set. Four of 72 rows overlapped a burst with 21.1 percent device utilization, above the 15 percent limit, despite overall utilization of 1.50 percent. No timing results from those forks enter the comparison.

## Paired extraction results

The second exclusive window preserved the release receipts, input hashes, generated benchmark classes and thresholds. It passed the same guard with 0.72 percent storage utilization over the measured intervals. A Ryzen 5 9600X running Linux x86-64 and Temurin 25.0.5.1 used six JVMs with alternating order, 180 ms of warmup and 220 ms of measurement per variant. Payloads and cache files were on tmpfs. The table gives medians across forks. Differences are calculated within each JVM before aggregation. Brackets show a 95 percent bootstrap interval over fork pairs.

| MiB | Operation | Before ms | After ms | Paired ms | Paired % [interval] | Before bytes | After bytes |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | hit | 0.488 | 0.434 | -0.053 | -10.52 [-16.48, -3.39] | 1,052,512 | 39,281 |
| 1 | miss | 2.331 | 2.183 | -0.142 | -6.10 [-7.34, -5.39] | 2,132,127 | 52,256 |
| 4 | hit | 1.935 | 1.693 | -0.240 | -12.16 [-16.60, -7.68] | 4,198,521 | 39,343 |
| 4 | miss | 9.106 | 8.543 | -0.556 | -6.15 [-7.56, -5.55] | 8,430,189 | 52,459 |
| 16 | hit | 7.887 | 6.850 | -1.062 | -13.46 [-17.26, -13.00] | 16,781,152 | 39,096 |
| 16 | miss | 37.036 | 34.452 | -2.517 | -6.81 [-7.43, -6.51] | 33,618,784 | 52,474 |

These short runs measure a warm filesystem and a repeating extractor. The largest miss takes tens of milliseconds, so only a handful of samples fit within each fork. The intervals describe these six JVMs. They do not estimate cold-disk latency or the effect on an entire Minecraft launch. The low heap requirement and the large reduction in transient allocation motivate the change independently of the timing results.
