# Compatibility and tests

The initial target is Minecraft **26.4.1** with official names, Java 25, Fabric Loader 0.20.1 and Fabric API 0.170.1+26.4.1. [Version pins](../versions/26.4.1.properties) also select Loom 1.20.2 and Gradle 9.9.4 for generation and game launches. Ordinary packaging uses the managed Java compiler directly.

## Supported surface

The [selection manifest](../versions/26.4.1.json) covers **200 static Fabric event fields in 74 families**. It selects 146 game, Fabric and callback types with 669 method and field bindings, counting inherited members and overloads. Run `cargo fabric --offline api` for the complete list or `cargo fabric api --json` for names, signatures, descriptors, event policies and module IDs.

| Fabric module | Fields | Examples |
| --- | ---: | --- |
| `fabric-lifecycle-events-v1` | 39 | Client, server and level ticks, loading, chunks, entities and block entities |
| `fabric-message-api-v1` | 31 | Client send and receive, server chat, commands and game messages |
| `fabric-entity-events-v1` | 31 | Flight, sleep, damage, death, combat, players, status effects and level changes |
| `fabric-events-interaction-v0` | 19 | Attack, use, block breaking, hotbar scrolling and pre-attack |
| `fabric-networking-api-v1` | 30 | Login, play and configuration connections, channels, tracking and disconnects |
| `fabric-screen-api-v1` | 2 | `ScreenEvents::BEFORE_INIT` and `AFTER_INIT` |
| `fabric-command-api-v2` | 2 | Register client and server commands for a dispatcher |
| `fabric-item-api-v1` | 7 | Clicks, enchanting, defaults, block transformations and client tooltips |
| `fabric-creative-tab-api-v1` | 1 | Modify output across creative tabs |
| `fabric-object-builder-api-v1` | 1 | Modify default entity attributes |
| `fabric-rendering-v1` | 22 | Client level extraction, render passes, cape visibility, item decorations, tooltips and model preparation |
| `fabric-advancement-api-v1` | 3 | Modify, replace and inspect loaded advancements |
| `fabric-loot-api-v3` | 4 | Load, modify and replace loot tables and edit drops |
| `fabric-block-api-v1` | 1 | Allow or veto fluid flow |
| `fabric-particles-v1` | 1 | Terrain particle tint |
| `fabric-recipe-api-v1` | 1 | Client recipe synchronization |
| `fabric-dimensions-v1` | 1 | Modify dimension attributes |
| `fabric-registry-sync-v0` | 1 | Dynamic registry setup |
| `fabric-permission-api-v1` | 2 | Permission decisions and offline context preparation |
| `fabric-transfer-api-v1` | 1 | Contribute item fluid storage rules |

Two deprecated level rendering fields refer to the same Fabric event objects as their replacements. Both `LevelRenderEvents` and `LevelExtractionEvents` expose `END_EXTRACTION` and `AFTER_BLOCK_OUTLINE_EXTRACTION`. Each pair shares a subscription and runs Rust listeners in registration order. These fields account for 198 callback IDs. The catalog also binds 28 screen methods, seven model methods and a per-item fluid provider for 234 distinct callbacks. The other 11 event factories map to specific Rust operations. Look for `adapter_methods` in the event report and `adapter` on members of the full declaration report. For factories and instance events see the [public inventory](fabric-coverage.md#methods-returning-events).

The 107 notifications return `fabric::Result<()>`. The other 127 callbacks run synchronously on the invoking thread. They include 51 ordered callbacks and 76 decisions, transformations or contributions. Each combines results in registration order. Async registration and parallel fan-out are unavailable for these 127 callbacks.

| Policy | Event count | Callback result inside `Result` | Continuation rule |
| --- | ---: | --- | --- |
| `StopOnFalse` | 26 | `bool` | Return on the first false |
| `StopOnTrue` | 3 | `bool` | Return on the first true |
| `AllTrue` | 5 | `bool` | Run every callback and combine with logical AND |
| `FirstNonPass` | 5 | `InteractionResult` | Continue while the result is `Pass` |
| `FirstNonNull` | 4 | `Option<InteractionResult>` | Continue while the result is `None`. `Some(Pass)` terminates |
| `Ordered` | 51 | `()` | Run every listener in order before Fabric uses the updated context |
| `FirstTriState` | 1 | `event::TriState` | Continue on `Default`. Both `True` and `False` terminate |
| `FirstEventResult` | 3 | `event::EventResult` | Continue on `Pass`. Both `Allow` and `Deny` terminate |
| `FirstSleepingProblem` | 1 | `Option<minecraft::BedSleepingProblem>` | Return the first built-in problem, or `None` to defer |
| `FirstTooltip` | 1 | `Option<client::Tooltip>` | The first supplied text or client component wins |
| `FirstItemStack` | 2 | `Option<ItemStack>` | Return the first stack, including an empty stack. Only `None` defers |
| `ChainComponent` | 4 | `Option<Component>` | `Some` replaces the live component for subsequent callbacks. `None` keeps it |
| `ChainPosition` | 1 | `Option<[f64; 3]>` | Pass the new position, including `None`, to the next listener |
| `ChainText` | 2 | `Option<String>` or `Option<Vec<u16>>` | Each listener can replace the current text. `None` preserves it |
| `ChainDirection` | 1 | `Option<Direction>` | Pass each result, including `None`, to the next listener |
| `FirstAdvancement` | 1 | `Option<Advancement>` | Stop at the first replacement, or defer with `None` |
| `FirstLootTable` | 1 | `Option<LootTable>` | Stop at the first replacement, or defer with `None` |
| `PermissionRequest` | 1 | `Option<PermissionValue>` | A defined value stops traversal, including false and zero. The node validates the value |
| `PrepareOffline` | 1 | `Option<String>` | Each listener reads the original context. Apply contributed names in order |
| `CombinedFluids` | 1 | `Option<ItemFluid>` | Collect every offered rule in order, preserving duplicates |
| `Consume` | 4 | `bool` | Run all after-mouse listeners and preserve consumption by any earlier listener |
| `ModelOcclusion` | 1 | `client::model::Occlusion` | Pass the latest choice to the next model listener |
| `ModelGeometry` | 6 | `client::model::Geometry` | Pass each block or item model decision to the next modifier in that stage |
| `ItemFluids` | 1 | `Option<ItemFluid>` | Collect rules registered for the selected item separately from the general provider |

[Permission callbacks](../crates/fabric/src/events/permissions.rs) may run concurrently on different calling threads. Keep them nonblocking and use the copied subject and key. The [combined fluid provider](../crates/fabric/src/events/offers.rs) gets item facts and returns a rule declared at startup. Fabric keeps the original container for transactions. Each Rust view of an advancement or loot table belongs to its current callback and cannot outlive that frame.

Ordinary frame callbacks run on the Minecraft client thread. The seven model modifiers can run during loading or baking and receive only Rust data. `BuiltInBlockModelsCallback::EVENT` runs during resource preparation. Its listeners may inspect Rust state, but live Java access returns `SecurityViolation`. Return `Some(client::Tooltip::Text(label))` from `ClientTooltipComponentCallback::EVENT` for visual-order text, or use `client_tooltip_with_java` to return a frame-bound custom component. Return `None` to defer.

`ClientSendMessageEvents::MODIFY_CHAT` and `MODIFY_COMMAND` run after the corresponding `ALLOW_*` event accepts a message. Use `register(|text| Ok(Some(text.trim().to_owned())))` to replace Unicode text or return `Ok(None)` to preserve it. Commands omit the leading slash. If a Java string contains unpaired surrogates, Unicode callbacks skip that value. Use `register_utf16` for exact code units. The next Unicode callback runs once the text is well formed again. A veto triggers the matching cancellation event and skips modification.

`ServerMessageDecoratorEvent::EVENT` runs in Fabric's default phase between its content and styling phases. Each listener sees the previous component and an optional online player. On a worker, outside a started server, with an inactive player, or with multiple servers active on the same thread, the adapter keeps the message unchanged without entering Rust.

`ClientReceiveMessageEvents::MODIFY_GAME`, `MODIFY_TITLE` and `MODIFY_SUBTITLE` pass live components, preserving siblings and formatting. For example, `message.siblings()?.pop()` selects the last styled child when present. Return the incoming coordinate array unchanged from `EntitySleepEvents::MODIFY_WAKE_UP_POSITION` to preserve the original position. `None` clears it.

`ALLOW_SLEEPING` supports Minecraft's four built-in sleeping problems. It cannot supply a custom message. For `MODIFY_SLEEPING_DIRECTION`, return the incoming direction unchanged to leave it alone.

`PlayerPickItemEvents::BLOCK` and `ENTITY` return a stack borrowed from the current synchronous callback. Return `Ok(None)` to keep looking. To choose a stack, use a view such as `player.main_hand_item().map(Some)`. Java receives that same object. Each invocation uses its own one-slot Java array and enters Rust once, even with several listeners.

`ItemClickBehaviorCallback::EVENT` exposes the hovered `Slot`, the cursor's `SlotAccess` and a typed `ClickAction`. Read through `slot.item()?` or `cursor.stack()?` and replace the hovered stack with `slot.set(held)?`. The mutable lists in tooltip and block transformation callbacks are borrowed `TooltipLines` and `BlockTransforms` views. Use `with_java` on the callback thread for methods outside the selected bindings. Prefer `EnchantmentEvents::MODIFY_WITH_LOOKUP` for registry access during reload.

`CommandRegistrationCallback::EVENT` receives the server command dispatcher, a build context and a `minecraft::CommandSelection`. Its client counterpart `ClientCommandRegistrationCallback::EVENT` takes a client dispatcher and build context. Both run synchronously on Fabric's calling thread. The borrowed dispatchers have separate Rust types. The build context provides `enabled_features()?.is_empty()?`. Keep the live views inside this callback.

When server commands and the server registration event are both active, the mod installs one Fabric adapter. Registration listeners run in order before Rust snapshots the command catalog for that dispatcher. A command added by a listener appears in that dispatcher and in subsequent reloads. Register the literal once. The [command fixture](../tests/fixtures/commands/src/lib.rs) exercises the first registration and rebuilding with different selections and feature sets.

`CreativeModeTabEvents::MODIFY_OUTPUT_ALL` provides `CreativeTabOutput`. Check enabled features or operator visibility before requesting the display or search stacks. Each list read creates a vector of borrowed stack views. Use `accept(stack, CreativeTabVisibility::SearchTabOnly)` to add an enabled single item to search results. Listeners run in order, so later callbacks see the updated output. During enchantment or block transformation reloads, `ResourceSource::is_built_in` distinguishes built-in data from external data packs.

For new mods, prefer `ClientConfigurationConnectionEvents::COMPLETE`, `ServerChunkEvents::CHUNK_LOAD` with its generated flag, and `ServerLivingEntityEvents::ALLOW_DEATH`. Fabric retains the older `READY`, `CHUNK_GENERATE` and player-specific `ALLOW_DEATH` callbacks for compatibility. Subscribe to the callback that has the timing and arguments you need. Login may run on the network thread. Its listeners must be thread-safe, and live game access requires the owner thread.

Channel registration and unregistration callbacks provide a borrowed `networking::ChannelList` for the Fabric list of identifiers. Like login callbacks, channel listeners may run off the owner thread. Client chat callbacks expose the optional signed message and sender separately. The borrowed `networking::GameProfile` and `networking::Instant` arguments refer to the sender and timestamp. These three views have no projected methods. Use `with_java` only on the owner thread. Chat selection adds the game-provided Authlib to the compile classpath without bundling it.

Live object views borrow the callback frame. The bindings cover players, inventories, item stacks, text components, entities, levels, chunks, block states, positions, screens, connection handlers and other callback data. Arrays and lists become `Vec`, nulls become `Option`, and strings cross as `String` or `&str`. The six copied enums are `Direction`, `EntitySpawnReason`, `FullChunkStatus`, `HitResultType`, `InteractionHand` and `Pose`. Overloads have distinct names such as `x()` and `x_with_double(...)`.

The scope follows Fabric mod authoring. Specialized entrypoints, arbitrary Java classes, rendering pipelines and general packet serialization are outside this catalog. The validation count describes generated and checked signatures. The GameTests below cover a subset at runtime.

### Extending the bindings

1. Select classes, members and Fabric event fields in the version manifest. Add a module's pinned sources and compile inputs when needed. Review the event invoker's result policy and the callback thread. List mutators under `writes` so the generated proxy serializes them and clears cached reads.
2. Run `cargo fabric generate`. Tree-sitter parses the selected Java source and the generator checks JVM bytecode. Inspect `target/fabric/bindings/inputs.report.json` for owners, descriptors, nullability and unsupported declarations. This command maintains the framework catalog. A mod author can package directly without running it.
3. Review nullability and enum order. A getter may return a nullable backing field even when its declaration lacks an annotation. The dedicated GameTest server can return a null message of the day.
4. Keep new derived datasets independently lazy. Add dependency edges in [usage.rs](../crates/fabric-codegen/src/usage.rs), implement the corresponding Rust and Java gates, and extend the first-use fixture.
5. Run `cargo fabric generate --check`, the projection tests and relevant GameTests. Check in the catalog, signatures, event API and generated Rust sources together. Keep downloaded game inputs in the cache.

## Managed JDK verification

On Linux x86-64, `cargo fabric --offline cache verify` rehashes the installed managed JDK's [selected inputs](../versions/26.4.1-jdk-linux-x86_64.json) when present. The selection covers the launchers, module image, shared class archives and listed native compiler and runtime dependencies. This check leaves the installation and receipts unchanged. It excludes custom JDKs supplied through `RUST_FABRIC_JDK`.

Keep the cache private. On ordinary launches the CLI hashes both launchers and uses a local receipt for unchanged files. A missing receipt or a change to the selected files' identities, lengths or timestamps causes a full check against the selected pins. An existing valid installation can pass offline even without a cached archive. Repair needs the verified archive or an online run. Java classes produced under the earlier Linux compiler policy rebuild once. A later Rust-only change can reuse the verified Java classes.

For a toolchain upgrade, first verify and update the archive pin in [the tools manifest](../versions/26.4.1-tools.json). Maintainers can compare the selected file digests with the pinned archive using Python 3.11 or newer. Add `--print` to inspect the replacement JSON. Review the selection before changing the input manifest. Ordinary packaging requires no Python installation.

```sh
python3 scripts/verify-jdk-inputs.py "$JDK_ARCHIVE"
cargo test --locked -p cargo-fabric checked_tool_install -- --ignored --nocapture
cargo test --locked -p cargo-fabric checked_java_reuse -- --ignored --nocapture
```

## Managed Gradle verification

The CLI checks the [selected launch inputs](../versions/26.4.1-gradle.json) when resolving managed Gradle. It hashes the two scripts, instrumentation agent, CLI, daemon and launcher JARs directly. Existing valid installs work offline without the ZIP. Repairs require the pinned distribution. This does not attest to every installed Gradle plugin or transitive build dependency.

Run `cargo fabric --offline cache verify` to check the installation and cached downloads without repairing them. When updating Gradle, update the version and distribution pin first. Use Python 3.11 or newer to derive and review launch pins from the verified ZIP.

```sh
python3 scripts/verify-gradle-inputs.py "$GRADLE_ZIP" --print
python3 scripts/verify-gradle-inputs.py "$GRADLE_ZIP"
cargo test --locked -p cargo-fabric checked_tool_install -- --ignored --nocapture
```

### Exporting server data

Use [`cargo fabric datagen`](datagen.md) to run a selected mod's generated
Fabric data provider. For example, `cargo fabric datagen -p lifecycle-fixture`
must produce `data/rustfabric_lifecycle/dimension/quarry.json` with the same
bytes as the packaged file. A mod without the opt-in entrypoint must fail
before Gradle starts.

## Relocated Java API checks

Run `cargo test --locked -p cargo-fabric checked_relocation -- --ignored --nocapture` to
package an adapter against the relocated text and key types and repeat with
the managed cache offline. Verification compares every relocated class and the
MIT notice with bytes derived from the pinned inputs.

The Maven Central artifacts [API](https://repo.maven.apache.org/maven2/net/kyori/adventure-api/5.2.0/)
and [Key](https://repo.maven.apache.org/maven2/net/kyori/adventure-key/5.2.0/)
contribute 342 and 11 classes respectively. A mod runs on the classpath,
so each input's module descriptor is excluded. The game supplies JSpecify.
JetBrains annotations occur only in metadata. For new pins check POMs,
Gradle metadata, licenses and class inventories. Verify signatures, nested
types, references and string literals with the managed JDK.

## Shared binding inputs

`cargo fabric generate` verifies all Minecraft and Fabric class and source archives against the [input manifest](../versions/26.4.1-bindings.json). Static coverage checks its pinned game client, Fabric API bundle and Loader JARs plus the normalized merged Minecraft bytecode. If that merged JAR is present and passes verification, coverage skips the binding sources and module pairs and leaves the worktree input list alone.

On a cache miss the CLI tries the existing project's Loom outputs, then uses the managed JDK and Gradle to resolve the exact inputs. Only a validated set is published under the cache lock. Each worktree keeps its own report and generated sources, including `target/fabric/bindings/inputs.report.json`. Changing the projection still reruns the parser and descriptor checks.

Check a warm installation with `cargo fabric --offline cache verify` and `cargo fabric --offline generate --check`. Ordinary mod packaging uses the checked-in schema. The cache stores local development inputs and must stay out of Git and distributed JARs.

For a version update, compare each Fabric module's classes and sources against its published [Fabric Maven](https://maven.fabricmc.net/net/fabricmc/fabric-api/) digests. For Minecraft, independently resolve and compare the complete class and source sets. Loom outputs can vary in ordering and timestamps. The importer validates the archive, bounds the expanded bytes and file count, then stores files in byte-sorted path order with fixed ZIP metadata and no compression. Recompute the two normalized hashes with the following command, using an independently generated Loom input list. The test prints both hashes and fails on a mismatch. Review the differences before changing pins.

```sh
RUST_FABRIC_BINDING_INPUTS="$PWD/target/fabric/bindings/inputs.json" \
  cargo test --locked -p cargo-fabric checked_loom_hashes -- --ignored --nocapture
```

## Test matrix

Run from the framework root on Linux x86-64. Skip rows marked **Deferred** until [platform verification](../TODO.md#platform-verification) resumes. Select ignored tests by name because the unfiltered suite includes cross-builds. Plain `cargo fabric test` builds a host development JAR. For release GameTests, build one Linux JAR and pass it to the same test command with `--jar`. For example, with the default Cargo target directory:

```sh
cargo fabric build -p hello-world --target linux-x86_64
cargo fabric test -p hello-world --jar target/fabric/hello-world-0.1.0-linux-x86_64.jar --client --server
```

Use the actual output path if Cargo redirects the target directory. `cargo fabric test --production` and unqualified release builds select all four platforms.

| Check | Command | Evidence |
| --- | --- | --- |
| Workspace | `bash scripts/check.sh` | Formatting, locked check, Clippy, tests, compile-fail doctests and staged whitespace |
| Local hook | `bash scripts/test-hook.sh` | Isolated Git fixtures exercise installation, existing hooks, forced local configuration, partial commits and staging during validation |
| Offline catalog | `cargo fabric --offline api UseItemCallback --json` | Rust parameter types, game names, continuation policy and binding key |
| Projection | `cargo test -p fabric-codegen` | Each validated event selected independently, dependency closure, enum conversion and an empty projection |
| Static translation | `cargo test --locked -p cargo-fabric checked_statics -- --ignored --nocapture` | Compare every native method with the pinned Java bytecode. See [static translation checks](#static-translation-checks) for dependencies and game verification. |
| Mod-specific generation | `cargo test --locked -p cargo-fabric usage_tests::checked_usage -- --ignored --exact --nocapture` | Generated sources, packaged classes, JVM first-use counts, feature variants and full-API controls |
| Debug selection | `cargo test --locked -p cargo-fabric checked_debug_event_selection -- --ignored --nocapture` | Check the linked discovery markers and packaged event adapters with optimizations off |
| Player context | `cargo test --locked -p cargo-fabric checked_actor_discovery -- --ignored --nocapture` | Compare lifecycle and command fixture bindings in debug and release |
| Standalone server transfers | `cargo test --locked -p cargo-fabric checked_usage_standalone_server_transfers -- --ignored --nocapture` | Compile isolated server transfer selections together and check the emitted classes |
| Section reads | `cargo test --locked -p cargo-fabric checked_sections -- --ignored --nocapture` | Compile all seven clip, stream and light combinations against game classes and exercise the generated bytecode |
| [Section neighborhood](section-light.md) | `cargo test --locked -p cargo-fabric checked_neighborhood_adapters -- --ignored --nocapture` | With the managed game, Mixin and Netty dependencies cached, compile the selected helpers and verify that the block stream is absent |
| Deferred target mismatch | `cargo test -p cargo-fabric checked_target_usage -- --ignored --nocapture` | Reject differing Windows and Linux binding selections |
| Code generation | `cargo fabric generate --check` | The checked-in API matches the pinned source and class descriptors |
| Host distribution | `cargo test -p cargo-fabric checked_host_distribution -- --ignored --nocapture` | Package and load HelloWorld in release mode for the current host. Check reproducibility, adapter and digest failures, and on Linux compare a native-only update with a clean JAR. |
| Linux x86-64 GNU libraries | `cargo test --locked -p cargo-fabric --bin cargo-fabric native::tests::checked_linux_ -- --ignored --nocapture --test-threads=1` | Check loadable ELF types, exported initializers, unresolved binding markers and native export/import. Requires `cc` and a linker supporting `-z nodlopen`. |
| Deferred four-target distribution | `cargo test -p cargo-fabric checked_distribution -- --ignored --nocapture` | Reproducible packaging and rejection of a wrong mod, missing initializer or adapter, incorrect dispatcher signature, missing or altered libraries and incorrect architectures |
| JVM interop | `cargo test -p cargo-fabric checked_jni -- --ignored --nocapture` | One Java adapter, one or 1,000 ordinary callbacks, 1,000 local listeners, nested dispatch, exception and panic recovery, 100,000 temporary references |
| JNI adapters | `cargo test --locked -p cargo-fabric checked_adapters -- --ignored --nocapture` | Exercise exception handling and concurrent method lookup in debug and release |
| Nested dependencies | `cargo test --locked -p cargo-fabric checked_nested -- --ignored --nocapture` | Check nested JAR packaging and recompilation after a supplied Java constant changes |
| Event filter suite | `cargo test --locked -p cargo-fabric jvm_tests::event_filters:: -- --ignored --nocapture` | Exercise release adapters and full-API fallback, rejected events, late registration, concurrent publication and reentry. This includes the snapshot, async admission and held-item JVM tests below. |
| Typed player snapshots | `cargo test -p cargo-fabric checked_snapshot_filters -- --ignored --nocapture` | Five selected release builds and one full release build, Java-first item keys, selected numeric and inventory fields, reentrant getters, player replacement, owned Tokio input and failed reads |
| Async snapshot admission | `cargo test -p cargo-fabric checked_async_admission -- --ignored --nocapture` | Per-listener saturation at slots 31, 32, 63, 64 and 1,023, Rust fallback at slot 1,024, scoped cancellation, nested disconnects, late registrations, failing observers and damaged session classes |
| Client reconnect | `cargo fabric test -p samples-fixture --features reconnect --client` | Two sessions opening the same world in one JVM, ten configuration and play callbacks per connection, live Java access by owner thread, scoped cancellation and unscoped shutdown |
| Server PLAY channels | `cargo test -p cargo-fabric checked_usage_play_channel -- --ignored --nocapture` and `cargo fabric test -p play-fixture --server` | First server event registration from a receiver, optional channel ownership, raw bytes at the payload limit, rejection of oversized input and output, wrong-player sends and reconnects with the same UUID |
| Held item filters | `cargo test -p cargo-fabric checked_held_ -- --ignored --nocapture` and `cargo fabric test -p interactions-fixture --features held-game --server` | Shared entry reads, server actor publications and per-player invalidation, rejection before native delivery, command and action integration |
| Interaction filters | `cargo fabric test -p interactions-fixture --client --server` | Both hands and logical sides, online subscription growth and the first non-pass decision in real Fabric |
| HelloWorld | `cargo fabric test -p hello-world --client --server` | Three inventory entries including resize and reconnect, native dispatch counts, dedicated-server isolation |
| [Published mod events](custom-events.md) | `cargo fabric test -p lifecycle-fixture --server` | Public JVM interfaces, a Java subscriber, Rust invocation, continuation, exception aggregation, phases and the single-listener Panama path |
| Initializers and events | `cargo fabric test -p lifecycle-fixture --client --server` | All three entrypoints, shared rendering aliases, ordered and concurrent callbacks, async work, live reads, writes and owned snapshots |
| Complete catalog registration | `cargo fabric test -p all-events-fixture --client --server` | Every adapter registers in the client JVM. The dedicated server loads only shared adapters. The log lists actual invocations |
| Reuse cached tools | `cargo fabric --offline package -p hello-world --target linux-x86_64` | Linux release with warm tool, target and Cargo caches |

For a minimal feature check use `cargo test -p fabric --no-default-features --features mc-26-4-1`. Repeat with `,async` or `,parallel` appended to the feature. Omitting the Minecraft feature must fail compilation.

The JVM test runs a small instrumented Java fixture under `-Xcheck:jni` with a 512-reference limit. It checks that 1,000 concurrent reads of the same getter in a single event make one Java call on the original thread. An injected getter fires a nested event while the outer workers wait. The inner callbacks must finish inline. The fixture also checks listener registration during dispatch and that a new event starts with a fresh read cache.

### Static translation checks

Use `cargo fabric api --statics smallestSquareSide` to inspect a method and `cargo fabric coverage --json` for the full translation report. Explicit Rust calls use the original pinned behavior and bypass JVM initialization and later mixins. Use Java when live changes matter.

The [Java oracle](../tests/statics/StaticOracle.java) runs on the managed JDK. It exercises the original `BlockPos`, `SectionPos` and `Mth` initializers and checks `StringUtil.isWhitespace` across the Unicode range. On the first run, `checked_statics` resolves the `positions` group in the [test dependency lock](../tests/statics/dependencies.json) and verifies each artifact by digest. Ordinary mod builds skip this lock.

For `Mth.ceillog2` and `Mth.log2`, the oracle checks values on both sides of each power of two, including signed overflow. The Rust translation replaces one lookup with a trailing-zero count only when the pinned class, table reference, normalization calls and instruction sequence match. Other Java arrays remain ineligible for this substitution.

Use `cargo fabric api --statics ceillog2` to compare the two implementations. `ChunkHeightAndBiomeFix.ceillog2` stays on the JVM because it evaluates `ceil(log(n) / log(2))`. At `n = 536870912` (2²⁹), the managed Linux x86-64 JDK 25.0.5.1+2 rounded the quotient one representable step above 29, so the method returned 30. An integer shortcut would return 29. The coverage report identifies `java.lang.Math.log(D)D` as the unresolved dependency.

For lighting section state, `layer_light_section_storage_section_state::neighbor_count` keeps its original getter name. The overload `neighbor_count_bi(state, count)` replaces the low five bits while preserving the upper three. Counts outside `0..=26` return `StaticError::InvalidBounds`. The oracle covers every signed byte and every valid count, both adjacent invalid counts, and both integer extremes.

After a game update, review the packed fields, initializers and argument checks before changing any class pins. An unrecognized class revision must keep the affected operations on the JVM. Run `cargo fabric generate`, then `cargo fabric generate --check` and repeat `checked_statics`. Run `cargo fabric test -p statics-fixture --server` to exercise the selected Rust methods in Minecraft and check for `RUST_FABRIC_STATICS_OK`.

### Real game tests

The launcher uses [Fabric's automated testing APIs](https://docs.fabricmc.net/develop/automatic-testing). The [shared client test](../tests/gametests/java/dev/rustfabric/tests/ClientSmoke.java) creates an integrated world. The [server test](../tests/gametests/java/dev/rustfabric/tests/ServerSmoke.java) exercises a dedicated GameTest server. Add mod-specific Java tests under `gametests/java`, their test mod metadata under `gametests/resources`, and exact filtered output expectations in `gametests/client-output.json` or `gametests/server-output.json`. These tests live outside the distribution JAR.

[HelloWorld's test](../examples/hello-world/gametests/java/dev/rustfabric/tests/InventoryTest.java) clears the inventory, places diamonds and an apple in nonadjacent slots, and waits for the changes to reach the client. While the screen stays open, the server changes the diamond count and moves the apple. These changes and two resizes must leave the entry count unchanged. Reopening the inventory shows the new contents. After reconnecting to the saved world, the test clears the inventory. Opening it a third time prints just the heading. The CLI requires this exact sequence.

```text
Player inventory:
Slot 3: Diamond x3
Slot 9: Apple x1
Player inventory:
Slot 3: Diamond x5
Slot 10: Apple x1
Player inventory:
```

The test mod counts generated bridge calls separately from Fabric ticks. The [unfiltered baseline](../benchmarks/events/inventory/README.md) exercises the same world test and output assertions. The counters stay outside the release JAR.

The [interaction fixture](../tests/fixtures/interactions/src/lib.rs) registers shared Rust callbacks. Its client and dedicated tests invoke real Fabric events with a player in the active level. They call a generated Panama export to inspect the Rust counters. The test harness compiles against the selected mod JAR. Loader receives that JAR separately and the harness contains only test classes.

Use the [builder guide](event-builders.md) to check predicate, change and session semantics. The [inventory benchmark](../benchmarks/events/inventory/README.md) compares warmed listener overhead with the previous Rust example and a direct Java listener. Keep timed forks separate from the client GameTests.

The [lifecycle mob test](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobTest.java) exercises a [Rust mob factory and spawn egg](../tests/fixtures/lifecycle/src/content.rs). It checks server creation, command summoning, egg use, tracking configuration, saved data and reloading. The server also checks the glider's ground placement, spawn weight and group sizes in plains and its absence in deserts. In the [client renderer check](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobRendererChecks.java), the dispatcher resolves a renderer for a new glider and its reused render state switches textures according to synchronized data bits. This exercises local state extraction. Network delivery requires a separate tracking test.

The [lifecycle item test](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ContentTest.java) exercises [Rust item factories](../tests/fixtures/lifecycle/src/content.rs) in the common initializer. It checks vanilla defaults, named registry entries, custom stack limits, rarity, durability, inventory splitting, Rust item-use outcomes, creative tab membership and saving and restoring a damaged stack with Minecraft's codec. The fixture also checks that registering items leaves the item ID table uninitialized and that late registration fails.

The [lifecycle fixture](../tests/fixtures/lifecycle/src/lib.rs) checks physical-side isolation, registration on a later tick, player lists and names, overloaded methods, snapshot order, async thread identity, independent registry initialization, and cache invalidation after a server write. The [extended event checks](../tests/fixtures/lifecycle/src/expanded.rs) cover level and chunk ticks, entity loading, network joins, screen dimensions, nullable block entities and Unicode messages. [Interaction checks](../tests/fixtures/lifecycle/src/interaction.rs) use [Fabric invokers in the running game](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/FabricEventsTest.java) to exercise return policies, enum arguments, nullable hit results and six object arguments in one call. The integrated server exercises the message-of-the-day write and restore. The dedicated test also accepts the nullable case.

The [catalog fixture](../tests/fixtures/all-events/build.rs) generates neutral Rust listeners for 116 shared callbacks and 118 more on the physical client. The Java bridge checks the distinct subscription count. Each Rust listener prints `RUST_FABRIC_OBSERVED` on its first invocation. The dedicated smoke test checks lifecycle order and rejects client callbacks.

The [client test](../tests/fixtures/all-events/gametests/java/dev/rustfabric/tests/InputChecks.java) distinguishes gameplay from explicit invocations. In the disposable integrated world it tracks a mob, changes its equipment and effects, observes a chest outline, cancels and then allows block breaking, forces a chunk tracking update, reloads data packs, changes dimensions and respawns the player. The `RUST_FABRIC_INVOKERS` lines then record the native entry sequence for direct calls to Fabric invokers and lookups. The screen checks exercise 21 keyboard and mouse routes five times across two screens and repeated resizes. A test-only mixin records calls at the Java dispatcher so the checks can distinguish repeated deliveries from a listener's first invocation.

For additional network coverage, set `RUST_FABRIC_NETWORK_EVENTS=loopback` for the client test. This second stage starts a dedicated test server bound to `127.0.0.1` on an ephemeral port. Use a fresh client test profile and complete Minecraft's server EULA process for it first. The test checks failed login and configuration attempts, exchanges a successful login query, enters PLAY and removes temporary channels in both directions. It requires one native entry for each of nine network events and reports `RUST_FABRIC_NETWORK_OK phases=3 entries=9`.

By default each GameTest profile lives under `target/fabric/loom/<package>/tests/<side>`. To isolate CI jobs, set `RUST_FABRIC_TEST_ROOT` for one command to an absolute directory owned by that job. GameTests then use `<root>/<package>/<side>`, with a separate side such as `client-vulkan` for a selected renderer. Use a fresh root for a clean world. The CLI leaves the profile in place for inspection. This setting has no effect on ordinary game runs, packaged JARs or Gradle project caches.

Each profile contains `test.log`. The dedicated test also writes `results.xml`. The client needs a display. On a headless Linux runner with Xvfb and Mesa, run the command under `xvfb-run -a` with `LIBGL_ALWAYS_SOFTWARE=1` and `ALSOFT_DRIVERS=null`.

### Running an existing server profile offline

The Fabric Installer can download missing files after Gradle has finished resolving dependencies. With `--offline`, a stock server uses its existing profile only if the launch manifest, entry points, library order, library SHA-256 digests and server JAR digest match the pinned versions. Classpath paths are relative to the launcher URL. Existing links to valid files work. A missing, stale or damaged installation stops before the game JVM starts, without repairing the profile. Prepare the same profile online first or use the verified Linux test cache below for new disposable worlds.

Only offline stock server launches pay this additional validation cost. They read the server JAR and seven loader libraries once per launch (about 65 MiB for this version). The shared test cache already checks those inputs and verifies unpacked members separately. Clients and ordinary online runs skip this preflight. Game and mod networking remain independent of dependency resolution.

A rejected offline launch leaves any prior profile log intact. A failed offline stock GameTest writes its new standard output to `offline-server-failure.log` in the mod’s generated Loom directory. Gradle diagnostics on standard error remain visible.

Run `cargo test --locked -p cargo-fabric checked_offline_server -- --ignored --nocapture` with warm managed Gradle inputs to check both valid and incomplete profiles without starting Minecraft.

### Reusing dedicated server inputs on Linux

For repeated tests in disposable worlds, create a private directory you own outside every test profile. Use mode 0700 and a real directory as the final path component. Use a fresh test root per run.

```sh
cache="$HOME/.cache/rust-fabric/server-tests"
mkdir -p -m 700 "$cache"
mkdir -p target/test-profiles
RUST_FABRIC_TEST_SERVER_CACHE="$cache" RUST_FABRIC_TEST_ROOT="$(mktemp -d "$PWD/target/test-profiles/server.XXXXXXXX")" \
  cargo fabric test -p hello-world --server
```

The opt-in server profile is `<root>/hello-world/server-shared`. The normal profile, clients, ordinary game launches and packaged mods are unchanged. Omit the variable for cold installation tests. Use the same mode for both sides of a comparison. Keep worlds, mods, logs, launch manifests and native extractions in their own profiles.

The managed launcher checks the [Minecraft server and Loader library pins](../versions/26.4.1-server.json) on every use. The [Fabric server metadata](https://meta.fabricmc.net/v2/versions/loader/26.4.1/0.20.1/server/json) gives the class path order. The server bundle provides SHA-256 digests for the nested libraries and game JAR. The server archive digest identifies a cache generation. Writers lock a generation, check new files before atomic publication and refill missing files. If a file fails validation, stop the affected tests and inspect it before removing that entry. A changed launch class path needs a fresh test profile. Keep the cache private and local to the user. Never distribute game files.

After a successful connected run, repeat with `cargo fabric --offline test` and the same cache. Exercise file reuse, corruption, link rejection and recovery without launching Minecraft with `cargo test --locked -p cargo-fabric checked_shared_server_cache -- --ignored`. This requires the managed toolchain and warm Gradle inputs. Offline mode governs dependency resolution. It does not disable game networking.

TODO for other hosts. This opt-in path relies on POSIX directory permissions, advisory file locking and same-filesystem atomic moves. Verify those assumptions and URI handling on macOS. Provide equivalent Windows access controls and test locks, path encoding and open-file replacement before enabling Windows.

## Binding selection and first use

The compiler builds the mod twice with matching features and target. Discovery links lightweight method and registration guards. The CLI reads their markers from linked data sections, follows receiver, parameter and return types, then emits a smaller Rust implementation and Java bridge. Rust still needs signatures for unused source code to type-check. Shared declarations provide those signatures, while the generated JNI implementations follow the selection. The CLI rejects stale catalogs, inconsistent targets and surviving discovery guards. A residual guard triggers a full rebuild before packaging. Use `--full-api` if calls are determined outside compiled Rust. A runtime branch can retain both paths. Retaining methods through `--full-api` or `fabric::retain_all()` never mounts client settings, starts a section stream or requests a Vulkan feature on its own. These services, like typed filters, still require a linked registration. The packager recompiles a full library when it discovers one.

The `.bindings.json` file next to a JAR records the mode, direct calls, dependencies, event signatures, maximum object and scalar arguments, source paths and SHA-256. Paths in `sources` are relative to `target/fabric/`. An empty mod has no dispatch export, adapters or game JNI methods. An unfiltered tick-only mod has one adapter with one object argument. HelloWorld selects the player and inventory screen in Java. It captures the inventory before invoking Rust and retains just the empty marker, count and display name per slot. No generated JNI getter or registry table is needed.

Run the matrix on its own when comparing timings. The shorter filter `checked_usage` also selects the PLAY channel and standalone server transfer tests.

```sh
cargo test --locked -p cargo-fabric usage_tests::checked_usage -- --ignored --exact --nocapture
```

The test writes `fabric/usage-matrix.json` under Cargo's target directory. The [Rust fixture](../tests/fixtures/usage/src/lib.rs) exercises Cargo features, a generic dependency, a macro, a trait object and an explicit reflection fallback. The [Java harness](../tests/fixtures/usage/java/dev/rustfabric/usage/Measure.java) runs each artifact in three fresh JVMs under `-Xcheck:jni`. It verifies zero registry reads during initialization, one installation per subscribed event, three tick messages for each active case, exact registry traversals and the Java field reads below.

| Snapshot use | Data transferred over three ticks | Registry loads |
| --- | --- | --- |
| Display one nonempty slot and one empty slot | Six presence checks, three counts and three display names | None |
| Read an item ID | Three presence checks and three item lookups | Item table once |
| Check durability and stackability | Three presence, damage, maximum damage and stackability reads each | None |
| Compare whole stacks and print debug data | Nine presence checks and six reads of every other field | Item table once |

The helper sends one presence byte per slot. Only observed fields follow each nonempty slot. A mod that needs registry keys without snapshot IDs also omits the Java object-to-index map. The Rust table persists for the life of the loaded mod, including across integrated world changes. Persist namespaced keys when saving data.

### Measured selection costs

These Linux x86-64 release measurements used Rust 1.100.1, the managed JDK 25, warm dependency caches and the same Cargo feature set within each pair. Every cell gives **selected / full**. Build times are a single run. Package time includes the native build. JVM startup here measures the two idempotent initializer calls inside a running JVM. Memory is used Java heap plus non-heap after the fixture, excluding native allocations. Both JVM numbers are medians of three runs.

| Fixture | Native build (ms) | Package (ms) | Initialization (ms) | JVM used (MiB) | JAR (bytes) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Empty | 1,823 / 4,782 | 2,258 / 6,386 | 79.07 / 79.07 | 18.12 / 18.20 | 175,198 / 392,543 |
| Tick only | 1,975 / 1,515 | 3,206 / 3,118 | 79.14 / 79.15 | 18.40 / 19.22 | 306,639 / 401,681 |
| Items | 2,017 / 1,615 | 3,249 / 3,257 | 84.34 / 85.10 | 18.18 / 19.19 | 325,467 / 418,989 |
| Blocks | 2,056 / 1,567 | 3,324 / 3,192 | 81.48 / 82.62 | 18.17 / 19.19 | 324,777 / 418,914 |
| Both tables | 2,052 / 1,593 | 3,305 / 3,217 | 82.07 / 86.45 | 18.19 / 19.18 | 328,051 / 421,088 |

All five selected JARs were smaller. The full builds after the first reused one compiled binding set. Selected builds paid for discovery and the change in bindings between fixtures. Small timing and memory differences may vary across runs. The measurements do not establish a general startup or gameplay speedup.

For the earlier unfiltered HelloWorld, the selected Rust implementation was 9,544 bytes and the full generated implementation was 756,461 bytes. Those numbers exclude shared type declarations. The single-platform Linux JAR was 478,863 bytes with selection and 584,570 bytes with `--full-api`, a reduction of 18.1%. The four-platform JAR shrank from 2,138,232 bytes to 1,776,776 bytes, a reduction of 16.9%. The selected universal JAR and both full-API controls produced the exact inventory output above. The catalog smoke session observed 47 distinct events on the client and 18 on the dedicated server, with 49 distinct events across both. The number fired can vary by world.

## Distribution checks

Only Linux x86-64 is in the current verification scope. The other rows record earlier checks from Linux. Confirm native loading on each target OS before claiming runtime support.

| JAR platform | Library format | Checks performed from Linux x86-64 |
| --- | --- | --- |
| `linux-x86_64` | ELF x86-64 | Native JVM loading, client and dedicated GameTests |
| `windows-x86_64` | PE x86-64 | Cross-link, exports, both native initialization handshakes and checked JNI callbacks with the Windows JDK under Wine |
| `macos-x86_64` | Mach-O x86-64 | Cross-link, architecture, exports and metadata |
| `macos-aarch64` | Mach-O ARM64 | Cross-link, architecture, exports and metadata |

The manual [compatibility workflow](../.github/workflows/compatibility.yml) defaults to Linux x86-64. It runs workspace, binding, managed JVM, host distribution and standalone consumer checks. The Linux library checks also reject hidden or undefined native exports and unresolved binding guards. The standalone job checks the installed skill against its templates and loads the generated Linux JAR offline. Run the GameTests in the matrix separately.

When platform verification resumes, enable `all_platforms` to run the full compatibility matrix. That run builds native libraries and runs checked JNI tests on four runners, assembles a JAR from those libraries, cross-builds another, and loads both on each native host. It runs game tests on Linux. The standalone job runs `bash scripts/test-consumer.sh "$(mktemp -d)"` on Linux. It creates a mod with no Java, Gradle or Maven on `PATH`, checks the installed skill, edits a Rust message and rebuilds offline. The first rebuild must reuse Java and encode just the library and its checksum. An identical rebuild must reuse the whole JAR. The job also builds all four release targets and loads the host library offline. Check each runner's result before claiming native runtime support.

For Linux x86-64 development, use `bash scripts/test-consumer.sh "$(mktemp -d)" --linux-only`. Both modes need a fresh directory outside the checkout so the workspace Cargo alias cannot shadow the installed CLI. By default the script keeps the CLI build, mod targets and managed tools in that directory. Use a filesystem with room for cold builds. The shorter run selects `build --target linux-x86_64` for portable release code and passes that JAR to both release checks, including the test-only static binding. It retains the development checks and skips other platforms' toolchains and linker inputs. Omit `--linux-only` only for the deferred four-target check.

To repeat the Linux checks with warm dependencies, set `RUST_FABRIC_HOME` to the absolute path of a populated managed cache and run `bash scripts/test-consumer.sh "$(mktemp -d)" --linux-only --offline`. Keep the shared cache outside the disposable directory. This run installs the current CLI and builds a fresh mod with Cargo and Cargo Fabric dependency resolution offline. It needs the Rust dependencies, managed JDK and Gradle distribution, Linux linker inputs and pinned static-analysis inputs already cached. Omit `--offline` to exercise first-time acquisition.

TODO for native Windows and macOS consumer runs. The current script relies on Linux build tools and GNU utilities. Adapt the isolated tool path and source-edit commands on each host, then verify that host's release JAR with the matching managed JDK.

`cargo fabric test --jar` verifies every native library in the JAR before loading the host library. Current JARs store the library and checksum paths in the compiled Java bridge and the SHA-256 values in separate resources. The verifier also accepts older bridges with embedded digests. Verification uses a fresh extraction directory even if the game has cached an older library.

When platform verification resumes, build on separate machines if needed. Check out the same revision and lockfile, run `cargo fabric native --out native` on each host, merge the four pairs of files and run `cargo fabric package --from-dir native`. For a mixed build, supply any missing pair with `cargo fabric native --target <platform> --out native`. Assembly verifies revision, lockfile, package, version, architecture and library digest. Use trusted builders. A digest detects a mismatched file and does not authenticate the builder. Custom dependencies with C toolchains, extra SDK symbols or platform frameworks may need this route. The built-in cross-link inputs cover the supplied Rust examples.

## Measuring dispatch

Run `cargo test -p cargo-fabric measure_jvm -- --ignored --nocapture` to measure a release library in the Java fixture. For Rust-only group dispatch, run `cargo test -p fabric --release --features mc-26-4-1,parallel compare_dispatch -- --ignored --nocapture`.

The following local measurements used Linux x86-64, a Ryzen 5 9600X, JDK 25 and four Rayon workers. Each JVM measurement is the median of seven timed batches after three warmup batches. Times include one Java-to-Rust event dispatch. The work is synthetic. Actual ticks, workloads and hardware differ.

| Work per event | Ordered local | Ordinary registration |
| --- | ---: | ---: |
| 1 short callback | 125 ns | 138 ns |
| 10 short callbacks | 147 ns | 3.69 µs |
| 1,000 short callbacks | 2.21 µs | 15.15 µs |
| 1 getter | 171 ns | 192 ns |
| 8 callbacks with 200,000 floating-point iterations each | 1.74 ms | 0.45 ms |

Ten ordinary callbacks sharing the same getter took 8.02 µs and performed one Java read. Scheduling and forwarding dominate that short workload. Use `register_local` for small ordered operations. Keep CPU-heavy callbacks independent, or capture one owned snapshot for a group. A single ordinary listener runs inline. A multi-listener event waits for its Rayon work to finish. Tokio tasks run independently with at most one pending invocation per listener.

The same harness measured a scalar call at 5.12 ns through JNI and 5.65 ns through Panama. Summing 4,096 bytes took 491 ns with a JNI byte-array copy and 384 ns with a preallocated foreign memory segment. The latter timing excludes filling the segment. These measurements do not establish a general Minecraft performance improvement. The production bridge uses Panama for initialization, JNI for typed game access and one bulk Java call per inventory transfer. Requesting item IDs also incurs a one-time registry transfer.

### Checking Java adapter reuse

Run `cargo test -p cargo-fabric checked_java_reuse -- --ignored --nocapture` to exercise a real managed compiler, a cache hit with no compiler available, and recovery from damaged output. Run `cargo fabric --offline build --debug -p hello-world` twice after provisioning. On a hit the second invocation prints `Reusing verified Java adapters`. When all inputs also match, it prints `Reusing verified mod JAR` and skips deflation. Each entry has to match the current name, order, compression method, length and bytes, including the manifest and resources. Compare both JAR digests and inspect the adjacent `.bindings.json` and `.sources.zip`. Only the mod JAR goes into the mods directory.

Edit just the text of HelloWorld’s `println!` and rebuild the same variant. The CLI should print `Reusing verified Java adapters` and report how many entries it reused. Each changed library has a 32-byte SHA-256 record in `META-INF/rust-fabric/<mod-id>/<platform>.sha256`. The generated Java contains the paths. The loader reads only its platform’s record and verifies extracted bytes before loading. A digest detects a mismatch within the package. It does not authenticate its publisher.

The [standalone test](../scripts/test-consumer.sh) repeats the edit with a same-size, backdated Rust file. The CLI fingerprints the mod's manifest, library file and Rust sources under its in-package library directory. For a library next to `Cargo.toml`, it checks sibling Rust files and the `src` tree. The scanner follows directory links only within the package and skips Fabric outputs. An external directory link forces a fresh mod compilation without scanning unrelated files. On Linux the fingerprint also includes file identity and change time to detect an edit reverted during a build. Touching an otherwise identical file can refresh the mod once. The current `#[fabric::init]` reads this fingerprint as a Cargo input in the mod crate. Discovery and all native targets share one fingerprint. A changed fingerprint at the end stops publication. A lock protects each native output while Cargo builds it and the packager reads it.

On Linux, run the following checks for edits during compilation and for stale mod unit tests.

```sh
cargo test --offline --locked -p cargo-fabric native::inputs::
cargo test --offline --locked -p cargo-fabric coverage::tests::checked_test_freshness -- --ignored --exact --nocapture
```

The first command covers an in-package source directory link that switches targets and switches back. The second runs the Rust test path from `cargo fabric test` against a disposable offline crate. It backdates two different versions of a unit test to the same time, checks the result of each run and exercises explicit feature selection. For mods that compile `#[fabric::init]` in the test harness, discovery and execution use one mod fingerprint. Filesystems with coarse change times can miss a rapid in-place edit and restore that leaves the same inode and timestamps.

Cargo still tracks dependencies, build scripts, files included from elsewhere and non-Rust assets. Use separate target directories if restoring those inputs with old timestamps or building against an older init macro. This check does not cover prebuilt libraries passed via `--from-dir`.

The ABI check in `cargo fabric test` extracts its host library under a private temporary directory in `target/fabric`. It removes that directory once the verification JVM exits. The CLI inspects a private copy of the JAR, preserving its filename. The verifier and any requested client or server tests all load that same copy, even if a concurrent build replaces the original. The copy is removed when testing ends. Existing native caches stay untouched. Minecraft continues to cache loaded libraries across game launches.

Run `cargo test -p cargo-fabric checked_host_distribution -- --ignored --nocapture` for the host. This test and the deferred four-platform `checked_distribution` test load the host binary and deliberately reuse a populated extraction cache to check missing, malformed and mismatched checksums. On Linux both tests also change one library, check that only its compressed entry and checksum change, and compare the resulting JAR byte for byte with a clean build.

The compiler key includes the managed JDK pin, ordered verified classpath, compiler options, relative source names and exact source bytes. The previous JAR supplies compiled classes only when its digest and compiler key both match the report. Cargo Fabric tries the requested variant first. For a single host platform with the default profile, it may also reuse verified class bytes between `--debug` and `--target <host>`. The sibling must have the expected platform, compilation profile and exact generated class list. Its JAR, native libraries and source archive never stand in for the requested output. The extra lookup skips receipts over 4 MiB, JARs over 64 MiB and class sets over 32 MiB unpacked. Without a verified match the CLI runs the Java compiler.

Cargo Fabric snapshots `java-classes` into a temporary, uncompressed classpath JAR. Its contents and each staged `nested-jars` dependency contribute to the key. The temporary JAR stays outside the mod. A nested JAR declaring an implicit classpath, an unrecognized classpath entry, an alternate JDK or ambient Java options disables reuse. A matching `.sources.zip` is reused. If it is missing or corrupt, publishing repairs it without rerunning the Java compiler. The sources archive contains generated Java only. Author sources contribute to the key without being copied into the diagnostic archive. Publishers of the same output variant serialize under `target/fabric/.locks`. Different variants keep independent destinations.

### Auditing JVM contracts

In each `.bindings.json`, `generated_classes` lists the dotted binary names compiled by the adapter compiler, including supplied Java sources and excluding precompiled class directories. Look up a hook's `jvm.owner`, `jvm.method` and `jvm.descriptor` together to distinguish overloads. An export points to the public Java method. A mixin or reflection entry points to the generated bridge method. A Panama memory segment overload shares the owner and uses the existing `segments.name` and `segments.signature`. The SHA-256 at `sources.sha256` covers the archive at `sources.adapters`. Run `cargo test -p cargo-fabric checked_hooks -- --ignored --nocapture` to compare the receipt with compiled class files.

### Sharing a display or game test host

`cargo fabric run` and `cargo fabric test --client` or `--server` can delegate a whole launch to a trusted scheduler. The default launch has no scheduler dependency. Only a per-user `game-runners.json` is consulted. On Linux put it under `$XDG_CONFIG_HOME/rust-fabric/` (normally `~/.config/rust-fabric/`). Its JSON object maps absolute, canonical workspace roots to absolute executable paths. The most specific ancestor of the manifest or current directory wins. Keep this file outside the checkout. Only configure runners you trust to execute your commands.

The runner receives `client`, `server` or `game` (a combined test), then `--`, the executable and its original arguments as individual arguments. Acquire the machine's lease before launching, preserve the inherited `RUST_FABRIC_ACTIVE_GAME_RUNNER` variable to prevent recursion, forward termination signals and hold the lease until the game exits. Return a failure if scheduling or the child fails. `cargo fabric doctor --print game-runner` reports the current executable or a blank line. The upstream Fabric test script uses the same runner. Ordinary packaging and tests without a game do not invoke it.

### Verify the build before measuring

Use the `.bindings.json` file published beside the JAR. Check `jar_sha256`, `platforms`, and `compilation` before timing. The effective Cargo profile is `compilation.profile`. The flag `compilation.native_cpu` records whether this was a host CPU build. For example, the default portable release uses `{"profile":"release","native_cpu":false}`. A host release built with `--native` sets `native_cpu` to true. A host development build with `--debug` also sets it to true and uses the `dev` profile. The existing `build` object describes explicit compiler overrides. Its `debuginfo` switch alone cannot distinguish release and development builds. Preserve the manifest and external build environment with measurements when using custom profiles.
