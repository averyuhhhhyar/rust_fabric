# Binding selection checklist

## Generate and precompute only what the mod uses

- [x] Discover calls in the linked mod under the selected Cargo features and target. The [usage fixture](tests/fixtures/usage/src/lib.rs) covers dependency calls, generic code, a macro, a trait object and conditional compilation.
- [x] Emit the [selected Rust bindings](crates/fabric-codegen/src/usage.rs), Java adapters and JNI helpers with their required types. Editors retain the full signatures. Event-free builds omit dispatch and adapter classes.
- [x] Load [item and block keys](crates/fabric-bindings/src/registry.rs) independently at first use. A stack's count or name requires neither table.
- [x] Gate derived data on actual consumers. Only observed snapshot fields cross JNI. The item identity map is specific to ID-bearing snapshots. [Contributor instructions](AGENTS.md) cover new datasets.
- [x] Retain reachable dynamic calls, provide explicit full retention for reflection and retry unresolved calls with all bindings. Record reasons and paths in the JAR's `.bindings.json` report. Reject inconsistent native target sets.
- [x] Exercise the five minimal fixtures, full-API controls and snapshot variants in the [JVM tests](crates/cargo-fabric/src/usage_tests.rs). Check generated code, JAR contents, JNI calls and registry reads. Compare the same inventory output in Fabric and record build, startup, memory and size measurements in [the test matrix](docs/testing.md#binding-selection-and-first-use).

## Framework expansion

Check items only after running their acceptance tests. The first checklist above
remains the regression suite for selection and lazy data.

- [x] Revalidate selection, Java transfers, the linked feature matrix and GameTests.
- [x] Audit dependencies, decoding costs, error handling and concurrency.
- [x] Run upstream Fabric checks, client and server suites with an explicit outcome for each.
- [x] Share Clap build settings and verify four-target releases and host-only debug builds.
- [x] Inventory all public static methods. Verify pure translations against the JVM.
- [x] Exercise generated mixins, early entrypoints and bidirectional Java interop.
- [x] Verify frame-scoped Vulkan hooks on a real device and the inactive path on OpenGL.
- [x] Compare the compute raytracer with a deterministic reference and test resource lifetime.
- [x] Run [the standalone test](scripts/test-consumer.sh) on Linux. Verify skill installation, offline Rust-only rebuilds, all four release binaries and host loading.

## Full Fabric API coverage

Target Rust-authored ports of any Fabric mod. Track the public surface of
**every** module in the pinned distribution and the Minecraft and Loader
contracts needed to use it. The [module inventory](docs/fabric-coverage.md)
separates generated events, other typed APIs and remaining work. Reconcile
it on every version bump with `cargo fabric coverage --fabric --json` for
individual declarations and `cargo fabric coverage --events --json` for
listener bindings. A class with one binding can still lack other methods.
Keep [dependency findings](DEFECTS.md) separate.

### First end-to-end content mod

- [x] Register entirely new items through typed Rust APIs. Support registry
  keys, factories, component defaults, behavior, creative tabs, translations,
  item models and generated resources. Verify give, use, save and reload.
  The [item fixture](tests/fixtures/lifecycle/src/content.rs) exercises the
  typed registration path, generated models and translations. The client
  verifies inventory synchronization and resource reload. [Reopening the save](tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ItemClientChecks.java)
  preserves the damaged tool and gem count. A Rust slot write reaches both
  client and server after reconnect.
- [x] Register new mob types through typed Rust APIs. Supply a Rust-backed
  entity factory, dimensions, category, tracking, persistence and spawn egg.
  Exercise the [mob builder](crates/fabric/src/content/mob.rs) on summon,
  save, [chunk reload](tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobReload.java)
  and a client tracking the same server entity.
- [x] Define custom mob attributes and AI goals in Rust. Cover defaults,
  [modifiers](crates/fabric/src/content/mob/attributes.rs), target selection,
  [goal priorities](crates/fabric/src/content/mob/goals.rs), conflicting
  controls and [start, tick and stop behavior](tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobBehaviorTest.java)
  on the logical server.
- [x] Configure natural spawning with typed biome selectors, weights, group
  sizes, [placement rules](crates/fabric/src/content/mob/spawn.rs) and spawn
  predicates. The [mob test](tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobTest.java)
  checks entries, exclusions and predicates. A [seeded server test](tests/fixtures/lifecycle/natural/README.md)
  exercises the vanilla weighted draw, surface rejection and insertion
  of the registered Rust mob in plains.
- [x] Register [custom entity renderers](crates/fabric/src/content/mob/render.rs) from Rust. Cover models, layers,
  textures, animation, render state extraction and resource reload. Verify
  the renderer on a client and load the same JAR on a dedicated server
  without resolving client classes. [Reload checks](tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobRendererChecks.java)
  cover a tracked mob after resource reload and again after reconnect.

### Complete the remaining public surface

- [x] Observe [ambient spawning](tests/fixtures/lifecycle/ambient/README.md)
  through ordinary server ticks with player distance checks, a saturated
  cap and a second wave after release. Require the custom mob and a
  vanilla control in the same population. Keep the seeded position test
  separate from this live tick test.
- [x] Map all 200 public static event fields in the pinned API to 198
  callback registrations. Preserve both deprecated rendering aliases.
- [x] Observe all [234 numbered callbacks](docs/fabric-coverage.md#which-callbacks-fired)
  on Linux. One client JVM reached 225 IDs in the integrated stage and
  nine more over loopback. Direct invoker and lookup probes exercised
  69 IDs, including 65 first observations. Explicit screen inputs produced
  105 native entries across 21 IDs. These counts overlap.
- [ ] Verify every event's behavior with real inputs and compare results
  with Java listeners. Exercise mutable data, replacement values, callback
  ordering, cancellation, exception paths, reload and thread affinity.
- [x] Provide catalog registrations for the 28 methods on screen
  instances, seven model-loading stages and the item-specific fluid
  provider. Verify the [descriptor and receiver](crates/cargo-fabric/src/coverage/fabric.rs)
  of each against the pinned bundle.
- [x] Identify all [47 event-returning methods](docs/fabric-coverage.md#methods-returning-events)
  by declaring module, owner, full descriptor and receiver. Report 36 catalog
  registrations and 11 [specialized adapters](crates/fabric-codegen/src/index/factories.rs)
  separately. Check both reports against the managed bundle.
- [ ] Exercise all 47 methods with other mods and across lifecycle boundaries.
  Verify per-receiver isolation and repeated initialization. Cover all
  six [custom event factories](docs/custom-events.md), attachment updates,
  registry remapping, creative tab output and game rule changes. Require
  a Java consumer and correct empty, single and multiple invoker behavior
  where applicable.
- [ ] Extend [typed block registration](tests/fixtures/lifecycle/src/content.rs)
  and block entities with more properties, interaction, block rendering,
  fluids, content registries and block lookups.
- [ ] Add registry sync, tags, components, attachments, serialization,
  persistent data and transactional item, fluid and custom resource storage.
- [ ] Cover recipes, loot, advancements, game rules, world generation,
  dimensions, biome changes, packs, load conditions, reload and data generation.
- [ ] Complete command trees, suggestion providers and redirects,
  permissions, chat, mod protocol negotiation and both directions of
  configuration and play networking.
- [ ] Complete screens, menus, client input, HUD, model loading, render
  passes, meshes, sound, particles, debugging and crash reporting.
- [ ] Track Loader entrypoints, optional mod integrations, public JVM
  extension points and version-specific mixin needs. Verify a Java mod
  consuming each new Rust-backed interface.
- [ ] Classify the [2,350 public declarations without a direct binding](docs/fabric-coverage.md#check-a-method-field-or-constructor)
  from the `48312e3` inventory. Identify existing adapters, aliases and
  compiler-generated bridges before adding missing Rust bindings. Include
  constructors, declared constants, inherited methods and callbacks that
  require a Rust implementation of a Java interface. Use
  `cargo fabric --offline coverage --fabric --gaps --json` to export the
  remaining candidates by module, owner, member and JVM descriptor.
  The 26.4.1 inventory has 1,989 candidates across 406 public types in 41
  modules after accounting for 231 listener methods, 37 typed operations,
  11 specialized event adapters and 82 compiler-generated bridges.
  Start with transfer (284), renderer API (214), data generation (153)
  and networking (150). Verify each operation against a Java consumer or
  the game before marking the corresponding capability complete.
- [ ] Compare public classes, fields, overloads, callback contracts and
  injected extensions against the exact pinned modules. Record supported,
  partial, missing and explicitly inapplicable entries with evidence.
  Do not count raw JNI access, custom Java in a port, a translated utility
  method or a successful catalog scan as a complete typed API.
- [ ] For each group, exercise a Rust-only consumer, generated adapters,
  negative and omitted-feature cases, and the relevant Linux client,
  integrated and dedicated server paths. Verify cross-mod interoperability,
  resource reload, disconnect and reconnect where applicable.

### Ports that need more than event registration

- [ ] **Machines and storage**. Extend `BlockApiLookup`, `ItemApiLookup`
  and `EntityApiLookup` with typed third-party providers, fallbacks and
  cache invalidation. Exercise sided access, simulated operations,
  nested transactions, rollback and concurrent viewers across chunk reload.
- [ ] **Vanilla behavior**. Cover flammability, oxidation and waxing,
  static and dynamic path types, villager interactions and vibration
  frequencies. Verify the result in vanilla AI, crafting and block updates.
- [ ] **Multiplayer**. Test [protocol registration and peer lookup](docs/mod-protocols.md)
  between distinct clients and servers. Cover required and optional peers,
  remote version queries, login and configuration handlers, payload
  codecs, tracking and reconnect. Use clients with and without the mod.
- [ ] **Rendering and resources**. Cover custom model resolution, emitted
  quads and transforms, fluid rendering, particle providers, streaming
  sounds, debug rendering and reload listener ordering. Validate resource
  replacement while a world is open and a server without client classes.
- [ ] **Data and tools**. Implement the Fabric data generator entrypoint
  and provider dependencies, overlay and resource conditions, registry-aware
  codecs, attachment updates and custom resource stores. Exercise two
  clean runs, pack replacement and rejection of malformed input.
- [ ] **Extension contracts**. Check public callback interfaces and
  injected Minecraft methods in addition to ordinary public declarations.
  Include access wideners, crash reports, Loader integration and the
  separate client and server test modules.

Use the [module table](docs/fabric-coverage.md#module-backlog) to locate
the declaring API. Capture a Rust mod and a Java consumer exercising the
same operation before marking a group complete.

## Java bridge and templates

- [ ] Extend the [Java bridge ownership audit](docs/java-bridge.md) to every generated companion class. Document which code needs JVM
  access or game-thread affinity and which logic should move to Rust. Check
  that moving work preserves Java compatibility and avoids extra JNI or
  Panama calls in hot paths.
- [ ] Check how templates are organized, shared and rendered. Remove duplicate
  logic, give each template a clear owner and verify that generated Java
  compiles, matches the Rust ABI and includes only what each mod uses.

## Example commit cleanup

- [ ] Squash all Vulkan raytracing example work into one commit, including
  its dedicated tests, shaders and documentation.
- [ ] Squash all Rust WorldEdit example work into one separate commit,
  including its dedicated tests, compatibility adapters and documentation.

Keep reusable framework changes separate when splitting mixed commits.
Preserve the original history locally, verify the final tree is unchanged
and refresh any test or benchmark references to rewritten commits.

## Platform verification

Development, builds, integration tests and benchmarks currently target Linux
x86-64. Use `--target linux-x86_64` for a release package or `--debug` for a
host-only development build. Keep the four-library release default intact.
Previous packaging checks describe the revisions tested. They do not establish
that current code runs on another OS.

The following work is deferred until Linux is production-ready. It does not
gate Linux milestones or renderer development.

- [ ] Rebuild and inspect portable releases for Windows x86-64, Intel macOS
  and Apple Silicon. Verify library selection, exports, architecture and ABI
  on each host with the [compatibility workflow](.github/workflows/compatibility.yml).
- [ ] Run managed-tool bootstrap, offline rebuilds, native extraction, JNI and
  Panama checks, client and dedicated-server tests on each of those hosts.
- [ ] Verify file identity, change times and backdated edits for
  discovery, selected builds and mod unit tests on Windows and macOS.
  Confirm unchanged builds stay fresh and retries cannot reuse stale mod code.
- [ ] Revisit Linux-specific TODOs. Exercise file locking, atomic replacement,
  native resource cleanup and concurrent builds on each platform.
- [ ] Check renderer capabilities and graceful disablement on actual hardware.
  Record driver and hardware limitations separately from packaging results.
