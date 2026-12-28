# Replay WorldEdit's own tests

The independent command probes in [the server suite](../README.md) cover observable behavior. This additional runner checks the upstream Java tests and their binary linkage. It uses the pinned [EngineHub WorldEdit revision](https://github.com/EngineHub/WorldEdit/tree/1139169747ba8c7ff164a0e1d4dd6556788eef63) for release `7.4.7-beta-01`. It never extracts source from a JAR.

## Run the three baselines

From the root, set `candidate` to a trusted Rust Fabric WorldEdit JAR. Use Python 3.11 or newer and Git. Cargo Fabric resolves its managed JDK and the pinned checkout supplies its own Gradle wrapper with a distribution digest. No system Java, Gradle or Maven installation is needed. Gradle resolves the revision's build dependencies on first use. Add `--offline` once the checkout, pinned release and all build dependencies are cached. Use `--source PATH` to reuse a clean checkout of that revision. Keep all outputs in new directories outside the source checkout.

```bash
suite=tests/worldedit-server
out=target/worldedit-replay
python3 "$suite/upstream.py" --out "$out/source"
python3 "$suite/upstream.py" --stock --baseline "$out/source" --out "$out/release"
python3 "$suite/upstream.py" --jar "$candidate" --baseline "$out/source" --out "$out/rust" \
    --bukkit-from "$out/source"
```

The source run executes all upstream Gradle test tasks. The Fabric JARs are checked with the same test bytecode. Each replay runs without the upstream project implementation classes on the runtime path. The runner places the original test classes first and checks JVM class origins for WorldEdit and Rust Fabric types. An unexpected implementation location fails the run. The official JAR is verified against its pinned SHA-512.

Use the same `--baseline` option with `--source-build` to compare the locally built distribution. The runner checks the recorded test bytecode, test resources and ordered runtime dependency hashes for each replayed module against the complete source run. Fabric keeps the pinned Loom game JAR. Fabric and Bukkit normally have no test resources. A standalone replay without `--baseline` still records its inputs but cannot establish that they match a prior source run. Repeat older source runs that lack the Fabric or Bukkit input records before comparing.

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

## Compare Fabric permission cases in isolation

After the source baseline, run the same six compiled Fabric tests against the [locally built Java distribution](../README.md) and the packaged Rust mod. Each JVM receives one implementation, the original test classes, test dependencies and the game libraries. The runner checks the ordered dependency hashes, test bytecode, exact JUnit identities and class origins. The Rust run also requires the packaged native permission bridge.

```bash
python3 "$suite/upstream.py" --build-reference --out "$out/build"
python3 "$suite/fabric_replay.py" --baseline "$out/source" --source-build "$out/build" \
    --jar "$candidate" --out "$out/fabric"
```

Reuse an existing build directory with `--source-build` if available. Use the same `--source` checkout for every step. On Linux, `--shared-server-cache` can point to the private cache populated by a dedicated server run. The output includes each suite log, the exact test IDs and the loaded implementation classes. These cases exercise permission mapping. Use the server and client runs for live behavior.

## Diagnose core suites independently

If JUnit discovery fails for a class, the Gradle run may omit other classes that could run. After the successful source baseline above, replay the original core classes in the same checkout, one outer class at a time.

```bash
python3 "$suite/core_replay.py" --baseline "$out/source" --stock --out "$out/control-core"
python3 "$suite/core_replay.py" --baseline "$out/source" --jar "$candidate" --out "$out/rust-core"
```

Supply the same `--source` path for all commands when using a custom checkout. The diagnostic verifies test bytecode, resources and ordered dependency digests before and after execution. It excludes the upstream implementation from the runtime path. It launches the test classes in a shared JVM with a separate JUnit discovery request per class. Static state can persist across requests.

A candidate replay uses the source run's test engines with the verified Minecraft server and its libraries. Prepare Loom first or pass `--shared-server-cache /absolute/private/cache` to use a warmed server profile. The candidate JAR cannot extend its classpath through its manifest. The report retains the original dependency inventory for comparison and records the actual ordered candidate dependencies separately under `candidate_runtime`. The stock and Java source controls still use their own baseline classpath.

Check `tests.json` and `suites.jsonl` for every suite's discovered count, individual unique IDs, statuses and failures. A disabled class contributes its discovered tests as skips. Cases absent due to a discovery error do not count as skips or successes. The diagnostic exits unsuccessfully if the inventory or statuses differ from the pinned reference. Compare `surface.json` for public class headers and directly declared public and protected JVM members under `com.sk89q`. These declarations alone cannot establish runtime compatibility. Keep this diagnostic separate from the complete Gradle result.

## Check the candidate in isolation

Run the seven candidate-only assertions on a completed candidate core replay. ManifestChecks verifies that the public WorldEdit version reports the packaged Fabric mod version and identifies the implementation as a mod. These exercise the packaged mod with the verified game libraries. They are separate from upstream JUnit results and the stock-compiled comparisons.

```bash
python3 "$suite/candidate_checks.py" --offline --baseline "$out/source" \
    --candidate "$out/rust-core" --out "$out/assertions"
```

Use the same optional `--shared-server-cache PATH` as the core replay. The managed compiler builds the manifest, sharing boundary, mixed NBT, actor, mask completion, placement and session checks together. Each runs with assertions and checked JNI in a fresh JVM. The four native checks run again with extraction blocked. A pass requires the expected failure in the first native call through the named bridge. Output includes class origins, runtime hashes and caller bytecode digests in `assertions.json`.

## Check compatibility overrides

Use the same inputs as the caller replay below. Add `--supplemental --check-native`
and choose a fresh output directory to run only the three checks in this section.
The runner checks the loaded class origins, compares 84 lines against the release,
recompiles the builder caller against the candidate and runs it against stock.
It also blocks native extraction for each chat caller and checks the failing export.
The normal caller suite remains a separate run.

[ChatChecks.java](ChatChecks.java) tests the text API calls used by command help and pagination, including nested styles on translated messages and clickable arguments.
Compile it once against the pinned stock release and its core replay dependencies.
Run that unchanged caller against stock and against the candidate in separate JVMs.
On the candidate, use only the caller classes, the verified candidate JAR and the
same game libraries as the core replay. Compare all 20 `RF_RESULT` lines, including
empty and styled literals, command and hover actions, decorations, numeric text
and translation arguments. These are call-level checks. The complete legacy text
library API extends beyond the covered WorldEdit signatures.

Run [BuilderChecks.java](BuilderChecks.java) with the same two classpaths.
Compare all 59 lines, including builder reuse, command output, style merges,
translated arguments, lookup order and the original errors for item and entity
hover payloads. Preserve empty arguments and the distinction between missing
keys and translated text. Also compile against the candidate and run against
the release to check the opposite direction of binary compatibility. With a
fresh native cache containing a regular file named `worldedit`, the candidate
must fail at `StyleFormat.layout` while initializing the JSON codec.

The upstream core replay includes the original `DeprecationUtilTest`. For additional cases, compile [OverrideChecks.java](OverrideChecks.java) once against the pinned release, then run its unchanged classes against the release and the candidate separately. Use the same managed JDK and the core replay dependencies. Check for five matching `RF_RESULT` lines, including both incomplete-override entrypoints, an inherited override, an invalid delegate and a missing annotation. This checks only the delegation guard and its annotation. The separate methods that depend on WorldEdit block and platform classes remain outside this check.

## Replay callers compiled against the published JAR

The supplemental checks exercise public JVM entrypoints for height-map filters, side effects, event dispatch, paths, string operations, legacy command contexts, vectors and region sorting. Run the source baseline and both core diagnostics above first. The stock diagnostic must pass. A failed candidate diagnostic can still provide a verified JAR and declaration inventory for individual caller checks.

```bash
python3 "$suite/caller_replay.py" --baseline "$out/source" \
    --stock "$out/control-core" --candidate "$out/rust-core" --out "$out/callers"
```

`VectorChecks` includes negative region and chunk boundaries, ties within a chunk, signed rounding and rotations at exact quarter turns.

`SplineChecks` compares linear and Kochanek–Bartels interpolation, segment boundaries, arc length and the order of callbacks during reparametrisation.

Use `--check ConvolutionChecks` to isolate one caller. Repeat `--check` for other callers. Keep `--source` consistent when using a custom checkout. The runner verifies the stock release digest, the ordered runtime dependencies, the test inputs and the direct declarations of each selected owner. It compiles the callers once against stock with the managed JDK. The distribution manifest names twelve optional adjacent JARs. The runner checks those names and requires those files to be absent before suppressing javac's path warnings. The candidate must omit its manifest classpath. Its JVM receives only the compiled callers, the candidate JAR and Minecraft’s pinned server libraries. Run the candidate core diagnostic first with the same game dependencies. Use the same `--shared-server-cache PATH` for a prepared Linux cache or leave it unset for warm Gradle and Loom caches.

Each selected caller runs in a separate JVM against each artifact with assertions and checked JNI enabled. Each artifact has its own native library cache under the fresh output directory. The native loader verifies the digest on each launch so the sequential JVMs can reuse the extraction. The bytecode must stay unchanged. The output includes class origins and the ordered observations in `callers.json`. The entity caller covers hanging positions, frame rotations and removal through a visitor. The bundled registry caller supplies plugin metadata and checks lazy loading, mutable display names, aliases, material identity and unknown defaults. The common registry caller checks all 15 public registry identities, plugin-defined keys, tree aliases and lazy biome tag reloads. The entity filter caller checks every removal alias, mob flag combination and category subset, including callback order, permission revocation and mutable flags. The 54 checks together produce 921 result lines on Unix and 924 on Windows. The managed JVM host determines whether the path checks include three Windows-specific cases. They cover the exercised calls only. Report them separately from upstream JUnit tests and in-game checks.

Use `--check AffineChecks` and `--check BlockTransformChecks` for rotations, composed transforms and block property updates. `--check DelegateChecks` exercises extent delegation, operation ordering and continuation. `--check StyleChecks` uses the generic component serializer interface to compare styled text, click and hover events, and malformed payloads.

Use `--check ComponentChecks` for keybinds, selectors, score values and block, entity and storage NBT references. The caller checks JSON, translated hover text, command payloads, immutable builders and invalid positions. It never resolves a selector or executes a command.

Use `--check PaginationChecks` to compare message widths, repeated calls, page navigation, console output and invalid pages. The caller requests the reference platform's own translations for errors. With `--check-native`, the first border must fail through `ChatLayout.border` when extraction is blocked.

Use `--check LifecycleChecks` for platform registration and retirement, `--check ProxyChecks` for actor identity and delegation, `--check ToolChecks` for bound input events, repeated idle notifications and restoring a saved selector and wand, and `--check SelectorChecks` for extending cuboids, polygon vertices and ordered CUI packets. These callers run against stock and candidate classes without an active game. The registered player GameTest exercises real command and Fabric callback delivery.

`ToolChecks` also compares distance-wand targeting and range limits, pattern sampling for both long-range build actions, and replacer block selection. The caller records when edits enter history and when the inventory flushes after a mask refusal, an exhausted limit or an exception from a pattern.

The same caller checks area and recursive pickaxe order, flood-fill sampling through a mask, and stack direction, inventory and limit behavior. The bridge bounds mining to the same 16,777,216-cell workspace as native selections. It rejects non-finite or oversized radii before writing. The upstream recursive tools have no equivalent workspace guard.

The tool caller also exercises the block query's clickable text, hover keys and light samples, plus the data cycler's property choice, permission override, allow list and edit limit. Its test registry supplies one legacy row and one platform translation service. The native click path reads the active configuration's mutable `allowedDataCycleBlocks` set on every use.

The floating-tree caller checks an empty target, a rooted stem, a floating tree and the first accepted edit under a limit. It compares the edit order of the JVM set, including air and snow.

Use `--check EventBusChecks` to compare registry completions on a caller-owned bus. The caller tests listener ordering, replacement list identity and case-insensitive edits across UTF-16 ranges in the last argument. This exercises the Java API independently of command routing in game.

Use `--check RoundChecks` for cylinder and ellipsoid volume, clipping, chunk and point order, outline pages, resize operations and sphere selection events. The command path uses the shared Rust integer-radius formulas. Fractional and out-of-range public radii retain JDK decimal conversion and flooring to match the original low 64 bits.

Use `--check DefaultSelectorChecks` for the seven saved selector types, dirty flags and explicit post-load behavior. This covers in-memory session defaults. It does not exercise a persistent session store.

Use `--check SessionStoreChecks` to compare UUID filenames, JSON settings, dirty flags, null and invalid data, and the no-storage implementation. Each caller uses its own temporary session directory inside its output folder. This checks explicit store calls only.

Use `--check ConvexChecks` for deferred vertices, face order, cloned clipping state and caller-supplied triangles. Both shape checks require the Rust region iterator and a shape-specific export. With `--check-native`, blocked extraction must fail first at `RoundGeometry.volume` or `HullPlanes.side` respectively.

Use `--check ArgumentChecks` for compass abbreviations, relative player direction queries, localized failures, configuration paths and radius limits. With `--check-native`, the initial direction lookup must fail through `CommandArguments.bearing` when extraction is blocked.

Use `--check HelpChecks` to compare command help links, hidden hints, alias suggestions and side effect buttons. The panel orders the supported public effects by their US labels even when the process locale changes. The checks inspect the hover text, translated descriptions and clicks for active, inactive and delayed settings.

Use `--check BlockMapChecks` for horizontal aliases, full-height keys, live views, bulk insertion order, null values, state-ID migration and registry rebinding in an isolated JVM.

Use `--check LegacyBlockChecks` for legacy spawner, sign and skull payloads, including JNBT setter behavior.

Use `--check FileSelectionChecks` to compare open and save extension ordering, actor file dialogs, cancellation and typed failures in an isolated directory. The port also applies its stricter relative name rules to typed file requests. On POSIX stores the separate session checks exercise final symlinks and directory aliases. Even with `allowSymlinks` enabled, selected links must stay within the chosen root. A returned Java `File` only identifies a name, so the caller must keep its parent directories stable through the open.

Use `--check TaskChecks` for future completion and cancellation, duplicate registrations, listener registration across threads, iterator progress and grouped reports. In the pinned upstream build the split methods leave the divisor at zero. A determinate group with positive total progress saturates to one. A zero total produces NaN. An indeterminate observation stops collection immediately.

Use `--check PatternChecks` to exercise the six built-in parsers, plugin registration, completions, buffered application, offset wrapping and malformed input. Randomized choices are checked against the permitted states. Fixed results also cover zero and negative weights.

Use `--check ItemParserChecks` to compare named and numeric items, legacy table overrides, actor hand lookup, NBT merges, malformed inputs and completions.

Use `--check ItemNbtChecks` for detached item serialization, entity identifiers, tag identity across copies and compatibility with legacy JNBT overrides. Item display names require a live platform. `--check JnbtTagChecks` covers all thirteen tag kinds, builders, immutable views, invalid types, nested lists and named binary streams. The candidate uses Minecraft's NBT implementation behind WorldEdit's JVM signatures.

Use `--check TraceChecks` to compare traced edits, failed action groups, event wrappers, and actor announcements.

Use `--check ShareChecks` for clipboard destination registration, alias collisions, validation, local serialization and completion callbacks. The built-in paste service exposes its names and supported format. Uploads remain disabled. Only the candidate-specific `ShareBoundaryChecks` calls the built-in service and checks that it refuses before serialization.

Use `--check LegacyClipboardChecks` for pre-flattening schematic conversions. It checks bed and banner colors, wall orientation, hanging directions, heads, notes, sign text, flower pots and the mutable NBT callbacks used by older plugins.

Use `--check FileClipboardChecks` for plugin stream I/O. The caller detects formats by reading headers, verifies the read-only MCEdit Alpha and Sponge v1 formats, and round-trips both v2 and v3 with negative coordinates, a custom origin, block tags and biomes. It checks which streams the adapter closes and exercises the deprecated uncompressed JNBT wrappers. The detached adapter accepts up to 1,048,576 cells, 65,536 entries per palette and 32 MiB per transfer. Test results compare the decoded data because platform metadata and timestamps can differ.

Use `--check SchematicChecks` for local schematic index startup, nested paths, cached polling, explicit refresh, configuration reload and shutdown. This compares snapshots with the original manager and exposes the original polling API. The port uses polling with a ten-second cache and honors explicit invalidation immediately. Directory watches are unnecessary.

The factory cases in `EditSessionChecks` cover centered and fixed-height regions, transformed bounds, polygon projection, mid-iteration transform replacement and rejected mutations. They run all three `Deform` modes through the edit context, including flat axes and factory changes after operation creation.

The gravity cases use real edit sessions with a detached world. They compare column reads and writes for fractional radii, clipping, block tags, reused source positions, masks and the first edit over the block limit. The Rust planner rejects coordinates outside the integer range, columns over 65,536 cells and scans over 16,777,216 cells before reading blocks.

Use `--check AdapterChecks` to compare display-name lookup against an isolated biome registry, including equal scores, missing metadata and UTF-16 edits. It also checks both vector deserializers, JSON escaping, enum fallback, immutable paired entries, checked I/O callbacks, buffer cursors and stream prefixes.

The stream cases preserve the pinned WorldEdit helper’s size reporting. On the managed JDK, a shortened prefix of a three-element stream can report three from `count()` without running the predicate. Collecting that prefix with `toList()` throws `IllegalStateException`. The caller checks both behaviors and verifies the actual elements separately through iteration.

Legacy extent cases in `EditSessionChecks` verify container clearing, ice replacement, failures before placement, biome delegation and the state observed by each side effect. They also compare world error translations and legacy item IDs. Modern edit sessions keep their normal placement path.

The located block cases in `EditSessionChecks` compare ordered duplicate positions, tagged values, operation retry, extended heights and the first and last states used for undo and redo.

Use `--check FactoryChecks` to compare context rebinding, region and layer visitation, paint masks, biome and item callbacks, offsets and failure accounting. The weather cases in `EditSessionChecks` also exercise the snow factory.

Use `--check PlatformChecks` for configuration-only platform registration, resource loading, reload, scheduler defaults and fluid registries. The stock compiler requires a `registerCommands` signature on the test provider. The method fails if called. The candidate runtime rejects Piston classes, and its command registration uses Fabric. The stock fluid categories start empty.

Use `--check MaskChecks` to compare mutable offset masks, unions, height boundaries, legacy biome queries and the active extent across nested requests. The splatter checks use deterministic outcomes at the threshold, at zero radius and after integer distance overflow. Use `--check-native` to verify that the public predicates require the native comparison used by the Rust brush.

Use `--check ConfigurationChecks` to compare standalone properties defaults, parent directory creation, type conversion, invalid values, reloads and platform options in an isolated working directory. The live mod loads its own managed configuration separately.

Use `--check AssetChecks` to compare registration order, duplicate extensions, cache hits, missing files, provider reload and height samples from local images. The mod checks encoded length and dimensions before decoding. Its built-in heightmap loader accepts up to 1 MiB of encoded data, at most 1024 pixels on either axis and at most 262144 source pixels. The square sample grid is limited to 512 pixels per side. With `--check-native`, the first request for heights must fail through `AssetColors.orient` when native extraction is unavailable.

Use `--check PathChecks` for path providers, detached directory listings, owner-only creation modes and cleanup of private temporary trees. The adapter refuses parent traversal and symbolic root or ancestor directories. A symbolic link inside a tree is removed as a leaf. Callers own the directory and must keep its ancestors stable throughout cleanup.

Use `--check TranslationChecks` for country, language and default fallback, built-in and custom archives, flat file precedence, locale listeners, concurrent rendering, and reload. This comparison uses local fixture translations. The mod ships the 473 English messages from the pinned source and accepts local packs without downloading other languages.

Use `--check DateChecks` for all direct `LocalSession` declarations and ten groups of date queries. The plugin and snapshot commands share Rust parsing and the session timezone. A whole date uses the midpoint between consecutive local midnights. Explicit clock values measure elapsed seconds from midnight. Calendar queries accept month zero, day zero, short-month overflow and two-digit clock rollover. Backup filename timestamps remain strict. The parser covers the tested subset of jChronic. Other natural-language guesses, partial matches and oversized fields are outside this comparison.

Use `--check RegenChecks` for immutable option snapshots, reset and extreme seeds, default overload dispatch and the empty world. The separate live `RF_REGEN_API` check covers a plugin extent with an irregular iterator, repeated points, block and biome callback order, and refusal before writes. The pinned game rejects supplied seeds. The port uses the same bounded detached generator as `//regen`. It snapshots the iterator before the first write, so an extent callback cannot change which positions the generator visits.

Use `--check EditSessionChecks` for legacy factory overloads, listener identity, buffered edits, ordered history, retry after a failed write, snapshot restores, per-actor undo and redo, filtered replacements, centering, stacking, overlapping moves, region resizing and chunk coverage. The generation cases check the null world, delegation by tree identity, an obstructed pine trunk, masks and partial completion at a change limit. The path checks compare pattern calls in placement order for reversed lines, hollow polylines, splines and a partial edit at the change limit. The queue checks record placement and removal order, partial failure and retry, and mode changes with active chunk buffering. The face and wall checks include repeated edges and corners. A custom region records the order of containment calls. The stock platform loads its own translation bundle under the fresh caller directory when a stack overlaps. The runner verifies complete declarations on the listed supporting classes. It checks origins and observed calls on the partial `EditSession` and `LocalSession` APIs. The caller initializes side effects before platform selection so the native denial reaches the launcher directly.

The hollowing checks cover repeated reads, callback failures, openings, shell thickness and ordered writes at the edit limit. The Java API bounds hollowing to 1,048,576 cells including the one-cell border, 65,536 expansion layers and 16,777,216 expansion visits.

Layer checks compare overlay offsets, column traversal, soil replacement below gaps and the committed prefix at a write limit.

Face and wall checks compare pattern samples in order across cuboids, angled polygons and fractional ellipsoids. A custom shape tests cached material identity, early termination and propagation of plugin exceptions. Hollow shapes support up to 16,777,216 cells including a one-block border.

Morphing checks exercise mixed liquid and air faces, simultaneous dilation across a fractional sphere, unchanged border writes, change limits and an exception thrown by a custom material. The caller-facing buffer allows up to 1,048,576 padded cells, 65,536 passes and 67,108,864 cell visits across those passes.

Weather calls in `EditSessionChecks` cover the lower endpoint of a thaw, a fractional radius across multiple pages, coarse dirt, flowing water, snow stacking, placement refusal and legacy default heights.

The flood cases in `EditSessionChecks` compare recursive and downward visit order, accepted and rejected seeds, callback failure and retry, negative-height depth limits, waterlogged properties and liquid spread. The caller keeps the visitor alive across operations and checks the identity of queued positions.

The garden cases in `EditSessionChecks` exercise tree tool world overrides, configured features, weighted flora, edit masks, limits and persistent leaves. The live `RF_GARDEN_API` fixture also checks command tool replacement and removal. The garden generator uses the command layout and bounds each vine at 1,024 pending branches to protect against repeating patterns that leave the target empty.

Expression checks exercise block and biome shapes, legacy material selection, callback caching and delayed reads for overlapping deformation. They use the same expression evaluator as the existing JVM expression tests.

Forest checks cover alias lookup, legacy tree delegation, surface scans, retry counts and layer callback order. The separate `EditSessionChecks masked-forest` diagnostic uses a disposable in-memory world and prints `RF_FOREST_MASK`. The original legacy forest generator clears a replaceable block directly on the world even when the edit mask refused the change. That write bypasses history. The port honors the refusal and skips generation. This deliberate difference stays outside the equal-output cases.

Chunk batching cases cover sorted commits, flushing on a mode change and retry after a delegate fails.

Distribution cases exercise live list aliases, caller-defined row comparisons and the reversal of ties on every sort. Terrain cases cover filtered height queries, world-clamped removals and cuboid movement.

The brush cases cover tool binding and range, masks, inventory and history on failures, sphere and cylinder brushes, and clipboard placement.

The edit-session shape checks compare every ordered pattern call across page boundaries, including repeated axes, signed heights, hollow shapes and interruption at the change limit.

Use `--check SnapshotStreamChecks` for dated path components, invalid dates, file modification times, legacy chunk paths, compressed streams, forward-only reads, directory and ZIP region stores, missing worlds and location conversion. `--check PackedChunkChecks` exercises all supported storage widths, out-of-range indices and mutation of the backing words.

For transforms, style conversion, block maps, convolution, side effects,
event dispatch, string operations,
legacy arguments, edit sessions, snapshot streams, packed chunk storage and sorting, the
runner requires a candidate-only Rust Fabric export and native bridge in
the class-load log. It also rejects an unchanged stock class for each
corresponding adapter. Record accessors and JNBT wrappers have no such
requirement.

Add `--check-native` to repeat each selected native caller in a fresh JVM
with a regular file in place of the private extraction directory. Each
control must fail at the expected export and native loader. A successful
Java fallback, a missing dependency or an unrelated crash fails the check.
This confirms the caller needs its native path. It does not prove that
every operation in that class runs in Rust.

The command context caller also verifies logging from the calling class and exercises malformed argument arrays. It checks the failed string operation in helpful JVM null-pointer diagnostics when enabled. Compiling without debug information can replace local variable names with slot numbers in those messages.

The vector caller checks signed packing, integer overflow, floating-point corner cases, coordinate order and invalid inputs. Scalar operations keep the Java record semantics of existing JVM callers. The Rust editing code uses its own block coordinates with the same WorldEdit packed layout. The upstream core diagnostic tests both primitive position lists.

The region sorter caller compares stable permutations for array and linked lists, including repeated references, signed coordinates and the radix and parallel thresholds. It also checks immutable lists and null elements. Both JVM overloads send coordinates to the same serial Rust sorter in one call. These checks measure correctness only.

The upstream parallel sort waits on worker futures. An interrupt can race a completed sort or a worker failure, including a null element. The caller checks that the interrupt flag survives and that the list is either fully sorted or unchanged on failure. It accepts either observed stock exception when a null and an interrupt compete. The adapter gives an existing interrupt priority after copying the list. An interrupt during native work is detected when the call returns, before updating the list. An interrupt after this check can arrive too late to stop the update. The serial overload keeps the interrupt flag and performs the sort normally.

## Identify missing core tests

Use the retained source run and both core replays from the same checkout. This offline comparison reads their JARs, test input records, launcher classes, class load logs and suite reports. It launches no JVM. Keep all three directories and their original paths intact. If you supplied a custom checkout, use the same `--source` again.

```bash
python3 "$suite/core_diff.py" --baseline "$out/source" \
    --stock "$out/control-core" --candidate "$out/rust-core" --out "$out/core-diff.json"
```

The JSON pairs each unique test ID with its owning suite and records both display names and statuses. A missing observation has a null status, including when discovery failed. A renamed case keeps its observed status even when that status also differs. The command writes the comparison before failing on differences or incomplete execution. Inspect the candidate's `suites.jsonl` for the original failures. A matching skip is still a skip. This diagnostic covers core only. The default reference is a passing replay of the pinned release.

For a separate comparison against the locally built upstream Java distribution, use the verified output of `upstream.py --build-reference` as follows.

```bash
python3 "$suite/core_replay.py" --baseline "$out/source" --source-build "$out/build" --out "$out/java-core"
python3 "$suite/core_diff.py" --baseline "$out/source" --source-build "$out/build" \
    --source-replay "$out/java-core" --candidate "$out/rust-core" --out "$out/source-diff.json"
```

If the mod replay used a private server cache, pass the same `--shared-server-cache` to `core_diff.py` to revalidate the ordered game dependencies. A comparison between the two Java references needs no server libraries.

This comparison requires a passing core replay with the same pinned test identity digest and matching build receipt, JAR and version. The report records the reference kind. Keep the complete source Gradle run and the two isolated distribution diagnostics separate.

`candidateKind` is `release` for the pinned official JAR and `candidate` for any other JAR. Comparing the source build with the official release checks only the Java baseline. Before reporting Rust results, run [the Linux release check](../README.md#check-a-linux-release) on the original build and match its JAR SHA-512 (`sha512sum "$candidate"`) to `candidate` in the comparison. The release check itself prints SHA-256.
