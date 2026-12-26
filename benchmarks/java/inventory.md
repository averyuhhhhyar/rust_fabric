# Java performance inventory

Each row identifies the **component**, **existing implementation**, **candidate** and **applicable workload**. The evidence ledger below uses the same IDs for baseline, implementation, result, checks, decision, reason, adoption and commit. A family can have several decisions. Unmeasured candidates remain open. Measurements on synthetic data and Minecraft are recorded separately.

## Inventory at the start of the workstream

The inspection started at `84cc5a6` with Minecraft 26.4.1, Fabric API 0.170.1, Loader 0.20.1 and Temurin 25.0.5.1 on Linux x86-64. It covered the Java templates, generator, Rust bindings and runtime, CLI packaging and version pins. The [bytecode inspector](README.md#inspect-a-packaged-bridge) read 2,603 method records from existing local builds and an additional WorldEdit candidate. These artifacts span multiple revisions, build profiles and feature sets. Use these sizes for triage only. Run comparisons on matched builds.

| Generated sample | Classes | Uncompressed class bytes | JNI declarations | Largest method | Code bytes |
| --- | ---: | ---: | ---: | --- | ---: |
| HelloWorld release | 5 | 14,095 | 1 | Library.extract | 353 |
| All events dev | 7 | 66,733 | 1 | ServerAdapters.install | 1,495 |
| Lifecycle release | 10 | 38,696 | 1 | ServerAdapters.install | 757 |
| Empty selected | 3 | 8,906 | 0 | Library.extract | 353 |
| Empty full API | 8 | 71,351 | 1 | ServerAdapters.install | 1,495 |
| Whole snapshot selected | 6 | 15,678 | 1 | Library.extract | 353 |
| JNI interop test | 4 | 11,909 | 1 | Library.extract | 353 |
| Static methods release | 3 | 9,670 | 0 | Library.extract | 353 |
| Adapters release | 5 | 14,684 | 2 | Library.extract | 353 |
| Hooks release | 22 | 25,895 | 7 | NativeBridge.reflect | 597 |
| Hooks with confined segments | 35 | 66,266 | 8 | NativeBridge.reflect | 597 |
| Commands dev | 6 | 32,472 | 1 | ServerCommands.applyWithEntities | 365 |
| WorldEdit candidate 2 | 9 | 33,199 | 3 | ServerCommands.applyWithEntities | 365 |
| Raytrace dev | 32 | 90,022 | 0 | Terrain.tick | 528 |

- The 27 `fire` methods and 41 `lambda$install$0` bodies had no explicit allocation or wrapper boxing sites. Event revision checks read a volatile value. Installation is synchronized and allocates a word list only on a new revision. The Rust publisher uses atomic subscription words and a release/acquire revision. Keep ordering and nested dispatch behavior under test.
- Eleven of 14 `catalog` bodies boxed an index. The iterator order defines the mod-local dense ID. A Minecraft numeric ID or reference map replacement must handle defaults, identity, missing values, lifecycle and registry remapping.
- Every selected inventory encoder uses a fresh stream and copies a result. Display names allocate a UTF-8 array per present slot. Current generated selection omits unused fields. The Rust decoder validates the selected layout and builds owned values. The lookup path initializes an immutable key table under a mutex.
- The reflection template resolves a method handle in a lazy class holder. Generated trampolines use `invokeExact` and field access is volatile, even on fields without declared volatility. Live references stay on the originating thread. Never relax field semantics based on timing alone.
- FFM array adapters allocate a confined arena, copy inputs and copy mutable results back. Direct void segment overloads avoid this allocation but validate lifetime, owner, bounds, alignment and writer aliasing. Primitive returns use an output slot separate from the status code. A per-thread Rust borrow stack retains capacity across calls.
- Native extraction hashes a complete byte array on the hot cache read and cold extraction paths. The resident size scales with the native library. Resource verification and atomic publication must survive concurrent loads.
- Server reads currently fetch one state per position. Updates call the world's mutation API in order and preserve prior values and block-entity tags for history. The client already visits only loaded chunks. The two use different block identity domains.
- Vulkan uses a stable FFM handle, a per-frame scalar downcall and a reusable camera packet. The renderer owns its queue and device. The optional ray query extension set is checked at device creation. Dirty section extraction and CPU submission must be timed separately from GPU work.

## Candidate register

| ID | Component and current implementation | Candidate and applicability |
| --- | --- | --- |
| D1 | CLI tool cache, pinned URLs and nested Fabric modules | Verified dependency graph with transitive and compatible version checks, provided versions, class collisions, offline reuse, optional groups, licensing, notices, module access, nested JAR versus relocation, four-target packaging |
| D2 | NativeBridge.Library full reads | Stream digest and extraction, cold and cache hit, concurrent corrupt-cache recovery, startup latency and retained heap |
| R1 | GameData item identity map and block/item catalogs | IdentityHashMap, fastutil Reference2Int/Long, Object2Int, direct native registry, generated IDs, Rust table, missing, rebuild and reload |
| R2 | Event filtering, registry and geometry metadata | fastutil Int2Int, Int2Long, Int2Object, Long2Int, Long2Long, Long2Object, Int/LongOpenHashSet, Int/LongArrayList, JDK, Eclipse Collections, HPPC, dense and sorted arrays, switch, identity, sparse and packed keys |
| R3 | Masks, section occupancy, selection, visibility and history | RoaringBitmap 32 and 64, BitSet, 512-byte long bitmap, sparse sets and Rust equivalents, boolean operations, iteration, count, transfer |
| R4 | Reflection, components, models, commands and resource metadata | Caffeine, bounded cache, ConcurrentHashMap, immutable table, Rust cache, recomputation, hit rate, eviction, contention, reload and reconnect |
| S1 | GameData stack fields and variable names | Stream baseline, exact array, bounded scratch, native segment, Rust-owned storage, direct UTF-8, UTF-16, offsets, string tables, AoS, SoA, separate primitives, generated field projection and fingerprints |
| S2 | Thread-local scratch, pools and arenas | Growth and shrink caps, game-thread and worker storage, recursive events, concurrent callers, stale data, overlapping regions, release after exceptions |
| S3 | Dynamic display names, identifiers, commands, chat | Repeated component conversion, small numeric arguments, string caching and deduplication with locale, resource, mutable component and reconnect controls |
| S4 | Object and array creation, captures, streams, iterators, boxing, temporary strings, exceptions | Verify after JIT, distinguish cold initialization from hot dispatch and serialization, avoid unnecessary dynamic allocation |
| F1 | JNI and FFM transfers | Primitive, array elements and regions, direct ByteBuffer, confined/shared/reused and heap MemorySegment, copy, mismatch, Java or Rust ownership, one-way read and return, round trip, snapshot, batched and pure-language controls |
| F2 | Native call descriptors and lifetimes | Stable Linker and SymbolLookup, layouts and alignment, raw pointers, upcalls, explicit status/return, bounded critical leaf versus ordinary call, safepoints |
| F3 | Binary buffers and transport | Agrona direct/expandable, primitive collections, message framing and ring, JDK, Rust, Netty pooled/unpooled, heap, direct, composite, refcounts and network-local ownership |
| F4 | Rendering scratch and native memory | LWJGL MemoryStack and MemoryUtil, FFM, direct buffers, reusable staging, stack bounds and alignment. Keep Vulkan handle and frame path free of JNI |
| H1 | Reflection.java.in and generated wrappers | Direct calls, cached reflection, invoke, invokeExact, generic and typed adapters, classloader isolation, JNI IDs, cold lookup versus hot call |
| H2 | VarHandle and subscription state | Plain, opaque, acquire/release, volatile, CAS and atomic update, JNI field, visibility, contention and ordering on ARM64 and x86-64 |
| J1 | HotSpot shape and startup | Inlining, escape and scalar replacement, bounds checks, loops, intrinsics, vectorization, folding, devirtualization and hierarchy analysis, call-site polymorphism, branch order, cold paths, code cache, compilation thresholds, deoptimization and safepoints |
| J2 | Source plus managed javac | JDK Class-File API and ASM versus source for build time, bytecode size, loading, JIT, signatures, synthetic methods, mixins, reproducibility, debugging and stack traces |
| J3 | Generated event subscriptions | Static, interface, method handle, switch, branches, balanced trees, dense, bitmap, split helpers, shared reads, early returns and specialized versus generic dispatch |
| J4 | Fabric and mixins | Plain Fabric, prior Rust, filtered, JNI, FFM, direct mixin, shared lookup or batch, mutable and dynamic listeners, reentry, panic, order and transition counts |
| Q1 | Worker queues | JCTools SPSC, MPSC, SPMC and MPMC, ArrayBlockingQueue, ConcurrentLinkedQueue, bounded JDK alternatives, Rust queues/channels, batches and shared ring, empty/full, false sharing, tail, cancellation, shutdown and burst |
| Q2 | Rust Rayon and Tokio execution | Synchronous baseline, virtual threads, platform pools, Minecraft executors, batching, blocking and native calls, carrier occupation, attachment and shutdown |
| V1 | Hot block, mask, numeric and geometry loops | Java scalar, HotSpot, optional Vector API, Rust scalar/auto/explicit SIMD, Java extraction plus Rust, feature checks and assembly inspection |
| V2 | Camera, transform and visibility | JOML, primitive scalar, batch and SIMD, projection, frustum, bounds, matrices, vertices, color and light conversion |
| W1 | World coordinates | BlockPos, packed long, integer and short arrays, section origin and 12-bit local, negatives, bounds, conversion and relative position cost |
| W2 | Chunk reads | World and JNI getters, bulk, local palettes, uniform, empty, packed storage, bits per entry, skip unmatched, sparse dirty, metadata, shared memory, heights, block entities and light |
| W3 | Block mutation | Ordered world API versus valid batching preserving lighting, callbacks, neighbor, client, entity, fluid, schedule, history and repeated-position behavior |
| W4 | Brigadier | Dispatcher, typed generated tree, per-argument versus one dispatch, Rust parsing, permission and redirect checks, custom mask/pattern, completion and error paths |
| W5 | WorldEdit commands | Original Java, prior Rust and optimized Rust, server and client. Include source-based fixture, instrumentation separated from stock |
| G1 | Private rendering comparison | Chunk mesh and model, buffers and transforms, scheduling, translucency, visibility, light, geometry, synchronization, frame pacing and memory. Keep source and results private |
| G2 | Hardware raytracing | Device gating, frame and handles, camera, lighting and material tables, dirty section batches, acceleration inputs, shader setup and scheduling, lifetime, disabled path and renderer recreation |
| M1 | Memory and collector | Heap allocation, retained objects, native, direct, RSS, peak, repeated lifecycle, classloaders, global references, young/old collections, promotion, concurrency, pauses and fragmentation |
| M2 | Tools and repeatability | JMH, JOL, jcstress, JFR, NMT, async-profiler, JITWatch, HdrHistogram, allocator counters, Rust benchmarks and platform counters |
| M3 | Optional dependencies | Compression, NBT codecs, binary encoders and native buffer libraries only for an observed bottleneck. Check supported APIs, attribution and redistribution |
| T1 | Concurrency and correctness | Real game, differential, malformed input, reentrant, thread ownership, pressure, shutdown, JNI checks, visibility stress, Loom and sanitizers |
| T2 | Integration and education | Real adoption, selected output and packaging tests, Agent Skills template, command documentation, reproducible evidence, independent review and platform limitations |

## Workload grid

- Test 0, 1, 2, 4, 8, 16, 32, 64, 128, 256, 512 and 1,024 listeners with 0, 1, 5, 10, 25, 50, 75, 90, 99 and 100 percent matches. Use shared, distinct, overlapping and dynamic predicates. Compare late subscriptions, ordered decisions, empty rejection and one eligible listener.
- Use 0, 8, 16, 32, 64, 128, 256 and 512 bytes, 1, 4, 16, 64 and 256 KiB, 1, 4, 16 and 64 MiB. Exercise reads, writes and round trips including both transfer directions. Compare transition and copy counts, CPU time, bandwidth, tails and managed versus native allocation.
- Vary successful, missing, sequential, random and skewed registry lookups. Include resizing, initialization, iteration, memory, reloads, tags, dimensions, biome, fluid and entity identity. Never assume numeric assignments survive registry changes.
- Vary empty, full and oversized inventories, absent stacks, selected count/name/identity, custom, supplementary and ill-formed text, malformed wire data, growth, recursion and simultaneous snapshots. Test disconnects, reconnects and repeated resource reloads.
- Use 4,096-voxel sections, 10 dirty sections per publish and 65,536-row server edits. Compare 32³, 64³ and 128×64×128 regions. Include sparse and dense, fill, set, replace, solid and hollow sphere, cylinder, walls, faces, copy, paste, move, stack, clipboard, schematic load/save/paste, rotate, flip, masks, patterns, regional operations, undo and redo.
- Exercise four vertices at 32–56 bytes each, batches, a 136-byte camera packet and renderer shutdown. Use normal settings with matching warmup, paths, settings, distances, scenes and world state, uncapped FPS and VSync off. Run one game client at a time. Isolate clean comparisons from builds and profiler runs.

## Evidence ledger

| ID | Baseline | Implementation | Result | Checks | Decision and reason | Adoption | Reviewed commit |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Inventory | Local builds above | Class-file site counter | Sizes above | Java 25 compilation and scan | Development tool. Bytecode counts cannot determine runtime allocation | Used for initial audit | Approved `ccb2ead` |
| M2 control | Volatile primitive store | Publish a fresh 256-byte array | 0 and 272 measured B/op on this JVM | 6 short validation forks, result checks, JIT, GC, JFR and NMT output, report unit tests | Integration instrument. Recheck controls on other JVMs. No application speed claim | Benchmark fixtures | Approved `7b0f694` |
| D1 development | Hand-built classpath | CLI verifies the selected lock closure | Four groups resolved online and offline, JMH help loaded | Unit tests cover cycles, conflicts, offline corruption and class shadowing | Adopted in tooling. No external library qualifies for bundling yet | Isolated development JVMs | Approved `a165e01` |
| M2 artifact checks | Profile and selected platform inferred from the file name | Validate the CLI receipt, JAR digest, selected API, target and each native image before comparing Java code | Paired release artifacts with byte-identical host libraries | Tests reject incorrect profile, native tuning, mismatched binaries and malformed sidecars | Exclude incomparable builds before scheduling long trials | Shared by section, event, reflection and cache comparisons | Approved `eaaa6bd` |
| D1 profiles | Four groups and no classifier selection | [Sixteen pinned groups](dependencies.md) including the four game LWJGL classifiers | All 16 resolved online and offline with matching paths on Linux | Conflict checks, JMH and jcstress launch, offline verification | Separate tool JVMs because jopt-simple descriptors conflict | Benchmark classpaths only. Platform JAR checks do not establish native loading | Approved `d913c30` |
| W2 loaded sections | Position-by-position world reads | Shared native-order clipped reader and uniform palettes | Array and scoped transfers agree on 14,858 world positions | Dedicated server, generated Java compilation, randomized clip and error handling | Adopted for loaded vanilla chunks. Keep ordered world reads for custom and missing chunks. [Both paired trials](sections.md#qualification) rejected by the disk guard. No timing claim | Server snapshots, optional client stream helper and WorldEdit. The changed reader matched its predecessor on 199/199 dedicated observations. Both matched 73/75 section probes against Java WorldEdit. Two invalid mask diagnostics differed. | Approved `f3769f6`, `c75afa0`, `a4abfc3`, `58700f0` |
| W2, G1 light | Live layer reads | Independent absent, uniform or low-nibble-first dense planes | Every dense cell matched the Java layer. Empty and uniform layers stayed lazy. | Real Java 25 DataLayer plus offset, length, empty, stale-region and selector checks | Optional when a consumer needs an owned snapshot. Avoid copying layers already available to the consumer | Selected `section.light` bridge. Private renderer evaluation retained locally | Approved `114f79a` |
| D2 extraction | Whole-library byte arrays | [Streaming cache validation](cache.md) and verified publication | Six paired JVMs on tmpfs. 16 MiB hit 7.887 → 6.850 ms, 16,781,152 → 39,096 caller bytes. Compressed JAR grew 737 bytes | Eight publishers, invalid entries, POSIX links and a 64 MiB payload with a 32 MiB heap | Use bounded transfers to avoid transient heap proportional to native size | Generated native loader for all mods | Pending review |
| R1 identity bootstrap | Catalog built by the first Rust request | Lazy Java class holder builds the immutable key and reverse tables together | Java can now serialize item IDs before Rust requests the catalog | Generated Java first invocation and independent universe in checked_usage | Correctness prerequisite for Java-first snapshots. Map selection remains open | Item identity snapshots | Approved `da84811` |
| F1, F2 scalar | Java integer step and dependent 8-byte reads | JNI, ordinary FFM, critical leaves, 256-step native batch | [Paired results](transfers.md#scalar-results) show no clear ordinary FFM lead over scalar JNI. Critical reads still cost more than Java native views | 10 balanced JVMs and checked JNI validation | Keep scalar loops local. Restrict critical experiments to bounded leaf operations | Isolated transfer fixture. No global critical-call flag | Approved `bb8ec71` |
| M2 reproducibility | Rotated order with manual checks | Validate balanced positions, isolate implicit options, fingerprint classpath directories and reset shared data | Six-fork section comparison preserved hashes of the JAR, Java fixtures and build inputs | 10 report tests, Java 25 scalar and GameTest experiments | Use for diagnostics and timing | Shared by the transfer and game fixtures | Approved `504f41c` |
| S1, S2, S3 | Per-snapshot streams and JDK UTF-8 | Bounded scratch and big-endian integer writes, retaining JDK text conversion | [Display inventory comparisons](snapshots.md) cover retained capacity, allocation and selected class size | 2,000 generated UTF-16 strings, nested failures, outliers, paired JARs, checked_usage and checked_jni | Keep independent byte results and drop oversized scratch. Reused streams and handwritten UTF-8 stay in the harness | Generated `GameData` for selected inventory and stack snapshots | Approved `c879037`, `74bfdf4` |

Candidate families still await paired measurements or a documented reason for exclusion. Do not infer a speedup from the inventory.
