# Registry identity comparisons

```sh
python3 benchmarks/java/jmh.py --offline --profile footprint --out target/registry-memory
python3 benchmarks/java/jmh.py --offline --profile gc --forks 1 --size 2048 \
  --access mixed --out target/registry-gc
python3 benchmarks/java/jmh.py --offline --size 2048 --access hot --forks 6 \
  --methods 'identity|referenceInt|registry' --out target/registry-hot
```

The runner locates the managed JDK, invokes the pinned JMH annotation processor and keeps its output in a dedicated class directory. The timing process launches independent benchmark JVMs. Each scored invocation makes 4,096 lookups of a reproducible query sequence, verified before measurement. The operation count normalizes the JMH score to one lookup. Each method uses one fork median per JVM for the summary and uncertainty estimate.

The `identity` and `referenceInt` paths use object identity. Other collection controls use ordinary equality on keys with no value semantics. They need a separate identity check before they could replace a reference map. `registry` models Minecraft's default-ID behavior, rejects unknown owners and translates reversed raw IDs to catalog order. The [server trial](sections.md) exercises the game's actual item registry, including stale and absent values.

## Object graph sizes

The following figures are reachable bytes counted in a dedicated Linux x86-64 JDK 25 process by JOL with its premain instrumentation. They subtract the same key graph of 16 bytes per item. Actual Minecraft objects have a different footprint. The graph still includes shared boxed integers. It is neither process RSS nor a measurement of allocations during lookups.

| Mapping | 2,048 entries | 32,768 entries |
| --- | ---: | ---: |
| IdentityHashMap | 65,592 | 1,048,632 |
| HashMap | 114,752 | 1,835,072 |
| fastutil Reference2IntOpenHashMap | 32,880 | 524,400 |
| fastutil Reference2LongOpenHashMap | 49,272 | 786,552 |
| fastutil Object2IntOpenHashMap | 32,880 | 524,400 |
| Eclipse Collections ObjectIntHashMap | 32,832 | 524,352 |
| Existing registry plus only the two remapping arrays | 16,416 | 262,176 |
| Reference map and both remapping arrays together | 49,296 | 786,576 |

The arrays can save storage when raw IDs occupy a dense range and another component already maintains the raw registry. A sparse range, mutable registry or an ID reassignment changes the tradeoff. Remapping must still verify object identity and preserve the mod's catalog order. Keep the setup cost and actual snapshot workload in the decision. Graph size alone does not establish a faster registry.

## Generated identity-only inventories

```sh
python3 benchmarks/java/identity.py --offline --profile gc --forks 1 \
  --before target/before/samples-fixture-0.1.0-linux-x86_64.jar \
  --after target/after/samples-fixture-0.1.0-linux-x86_64.jar \
  --items 1686 --out target/item-diagnostic
```

For a paired trial use a temporary clean checkout at one revision and the same lockfile for both builds. Run `cargo fabric --offline build -p samples-fixture -F identity --target linux-x86_64` for the baseline, substituting the host target as needed. Copy the release JAR and sidecars from `target/fabric` to `target/before` before rebuilding. In that checkout apply only [the identity lookup patch](identity/fastutil.patch) with `git apply benchmarks/java/identity/fastutil.patch` and repeat the same build for the candidate. Copy that release and its sidecars to `target/after`. Use the matching JAR names in the example above. The samples fixture selects an inventory. The usage fixture’s `identity` feature selects one stack and cannot serve as this control. The patch is a fixture input. Ordinary builds use the JDK map.

Retain each adjacent `.bindings.json` file under the same base name as the JAR. The runner requires the same native bytes and selections, a single inventory filter, just the item field and distinct generated item table classes. Each loader builds its own table from the same fixture objects. The 1,686-item model uses the measured registry cardinality. A larger 32,768-item case probes growth. Both are synthetic catalogs.

For each distribution the harness checks all serialized bytes of 64 inventories against an independent big-endian oracle. A distinct but equal item must be rejected. It also checks that each catalog iterates once. The linear, sparse, uniform and hot distributions measure complete inventory serialization after setup. Use even fork counts and balanced order for timing, with GC and JIT in separate runs. These comparisons omit the first table initialization and all real player access.

In a diagnostic pair of portable Linux x86-64 releases the candidate used Minecraft's fastutil `Reference2IntOpenHashMap` with `-1` as its missing value. It preserved native bytes and the selected fields. The item-table class grew from 1,635 to 1,643 bytes, all classes from 30,397 to 30,426 bytes and the JAR from 381,403 to 381,442 bytes. Both serializers allocated the same 232 caller-thread bytes per full 41-slot inventory and 88 bytes per sparse inventory in the short GC checks at both registry sizes. Storage required by a retained identity map is a separate cost from the independently owned result array.

### Timing qualification

Two eight-fork comparisons of the 1,686-item case failed the same interference limits. In the first, the development CLI rebuilt during setup and dirty pages reached 197 MiB. In the second, a prewarmed binary reduced writes by the measuring process to 24 KiB. Disk activity nevertheless reached 54% during a window, and one anomalous disk counter coincided with other I/O evidence. Both complete timing sets were excluded.

A separate comparison of the same 1,686-item model completed six paired JVM forks on Linux x86-64. Each fork warmed both serializers. Half measured the JDK map first and half measured fastutil first. For batches of 64 inventories with 41 slots each, the median change in time per inventory was −8.09% for uniform access and −4.51% for hot access. The paired 95% bootstrap intervals were [−11.24%, +8.70%] and [−9.59%, +16.53%]. Both primary intervals include zero. In all six hot pairs the first measured serializer was faster. Linear access favored fastutil, but it was a secondary control. Keep the JDK identity map. These results cover generated Java serialization with a synthetic registry. They exclude startup, JNI and real game access.
