# Primitive registry and coordinate containers

```sh
python3 benchmarks/java/primitives.py --offline --profile footprint \
  --size 2048 --out target/primitive-footprint
python3 benchmarks/java/primitives.py --offline --profile gc \
  --forks 1 --size 32768 --out target/primitive-diagnostics
python3 benchmarks/java/primitives.py --offline --forks 6 \
  --shapes IntInt IntLong LongObject --phases mixed hot build \
  --out target/primitive-focused
```

Choose a shape by key and value, for example `IntLong` maps raw IDs to a one-bit listener mask and `LongObject` maps packed block coordinates to an existing row object. Set and list modes use the same source values. The generated source for every tested shape is kept beside the results. Direct, type-specific loops keep collection access out of reflection or generic per-key wrappers. They compare JDK boxed collections, Minecraft's pinned fastutil and an isolated Eclipse Collections release.

The lookup, insertion and traversal phases use separate measurements. A build is a whole insertion pass starting with a new default or pre-sized container. An iteration operation is a single entry in one complete pass. Queries use 4,096 probes per batch. Every inserted key and its missing neighbor are verified against the generating formula. List phases use only valid indices. Packed coordinates round-trip signed X, Y and Z ranges used by the fixture. Zero values indicate misses in the generated non-list workloads.

Use the JOL footprint option only in an isolated diagnostic process. These graph sizes include keys, values and collection storage reachable from each root. Shared objects can appear in more than one independently measured graph. Summing the rows would overstate retained memory. The Java object identity experiment uses the separate JMH registry harness and explicitly measures the key graph by itself.

These tests cover temporary collections and read-only numeric data structures. They cannot replace real world tests for registry or tag invalidation. A cached primitive ID is meaningful only while the owning registry and its assignments remain valid.

## Masks and cache behavior

```sh
python3 benchmarks/java/run.py --offline --group bitmaps \
  --source benchmarks/java/src/rustfabric/bench/Masks.java \
  --main rustfabric.bench.Masks --out target/section-mask \
  --profile gc --forks 1
python3 benchmarks/java/run.py --offline --group cache \
  --source benchmarks/java/src/rustfabric/bench/ComponentCache.java \
  --main rustfabric.bench.ComponentCache --out target/component-cache \
  --profile gc --forks 1
```

The mask cases compare 64 primitive words, JDK BitSet, sparse integer sets and 32- and 64-bit Roaring representations. The 64-bit representation stores the same local indices as the other contenders. The workload checks intersection, union, difference, population count, visiting set positions and serialization. These are collection operations on 4,096 positions and do not include a world read or edit. Choose one or more positional shape arguments after `--` to limit the run. The full default covers empty, sparse, scattered, half-full, layered and dense sections.

The label workload converts generated component text to UTF-8 across two generations. It compares direct conversion, eager immutable tables, a concurrent map, an access-ordered bounded map and Caffeine. It checks misses, eviction and reload behavior for controlled uniform and skewed accesses. This model assumes one stable source string per key and generation. Minecraft components can depend on custom data, player state and language. Never share the generated label table across different reload generations or use this model to justify caching mutable stack state.

## Diagnostic object graph sizes

The 2,048-entry JOL run on Linux x86-64, Java 25 reported the following total reachable bytes per individual container. Values are single graph inspections. Object keys and rows, cached boxed values and array excess capacity are included when present.

| Shape | JDK | fastutil | Eclipse Collections |
| --- | ---: | ---: | ---: |
| IntInt | 146,512 | 32,880 | 32,840 |
| IntLong | 158,696 | 49,272 | 49,256 |
| IntObject | 147,520 | 65,648 | 65,632 |
| IntSet | 114,784 | 16,456 | 16,440 |
| IntList | 43,912 | 11,144 | 9,216 |
| LongInt | 163,904 | 49,264 | 49,224 |
| LongLong | 175,080 | 65,656 | 65,584 |
| LongObject | 163,904 | 82,032 | 81,992 |
| LongSet | 131,168 | 32,840 | 32,824 |
| LongList | 60,296 | 22,248 | 18,392 |

For the map and set cases here Eclipse Collections saved at most 72 bytes relative to Minecraft's fastutil. The tested lists used less allocated capacity in Eclipse Collections. These results do not separate growth policy from implementation, and the extra library would add its own classes and metadata. No production dependency was introduced for this experiment. See the separate [identity study](registry.md) for objects with identity-based semantics.

## Incoming block-entity rows

`EntityRows` compares the index built by `ServerCommands.readEntities` and probed by
`applyWithEntities`. One operation constructs and validates the entire row index
and scans one ordered edit window. Both the control and candidates see the same
decoded objects, eligibility holes and budget boundary. The row whose previous
tag exceeds budget is probed before stopping. The current JDK map with its
conditional BitSet is first in fork zero. Compare it with a plain boxed map and
a fastutil primitive map initially sized for two entries. The latter uses the
existing managed game dependency.

Compile `Meter.java` and `EntityRows.java` with the managed JDK and the `registry`
group. Invoke `rustfabric.bench.EntityRows verify` with `-ea` for timer-free
per-row reference checks, checksums, unsorted input and malformed final keys.
For measurements, give each case a separate output directory and fresh forks.

```sh
python3 benchmarks/java/run.py --offline --group registry --balanced --forks 6 \
  --source benchmarks/java/src/rustfabric/bench/EntityRows.java \
  --main rustfabric.bench.EntityRows --out target/entity-rows-sparse -- measure sparse
```

| Case | Rows | Tags | Traversal |
| --- | ---: | ---: | --- |
| small, below, threshold | 125, 255, 256 | 1 | Last row tagged |
| quarter, above | 256 | 64, 65 | Either side of the density cutoff |
| dense | 4,096 | 4,096 | All tagged |
| empty, last, sparse, mixed | 65,536 | 0, 1, 65, 655 | Whole edit window |
| blocked, prefix | 65,536 | 655 | Through row 0 or 128 inclusive |
| holes, repeated | 65,536 | 655 | Skip every third row or reuse one position |

The large count matches a WorldEdit history window. Tag counts and placement
are controlled inputs. Report time and allocations per window. Use a separate
diagnostic run for GC. Verification loads the classes before the first batch,
so startup costs require fresh process evidence. This kernel excludes wire
decoding, JNI, NBT, world access and undo. Before changing the bridge, confirm
the effect in a real tagged edit with identical previous states, ordered
updates, replay, history and completion indices.
