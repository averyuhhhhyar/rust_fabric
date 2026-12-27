# Fabric API coverage for Minecraft 26.4.1

This is the starting inventory for [full typed mod support](../TODO.md#full-fabric-api-coverage).
A Rust-only mod should be able to declare content, implement behavior and
exchange data with existing Java mods. Generated JVM adapters may implement
the contracts that Minecraft or other mods must call.

## Reach at `0d5d515`

The [pinned Fabric API](../versions/26.4.1.properties) contains 45 nested
modules. Of these, 42 expose public types under `net.fabricmc.fabric.api`.
The scan found **391 public top-level types and 322 public nested types**.
It includes only nested types with public enclosing types.

- **64 top-level types** have a generated route. They comprise 56 event
  owners, four typed views, the `EnchantingContext` enum and three owners
  of translated static methods.
- Fourteen top-level types have specialized access through
  [server commands, permissions and networking](../java/bridge/ServerCommands.java.in),
  [screen integration](../java/bridge/client/OptionsPage.java.in), key mappings, menus or
  [content registration](../java/bridge/content). Three also have generated
  events (`CreativeModeTabEvents`, `CommandRegistrationCallback` and
  `FabricDefaultAttributeRegistry`). Counting each once, **75 top-level
  types** have at least one route across 17 modules. **316** have no
  identified direct route.
- The nested builders `FabricEntityType.Builder` and
  `FabricEntityType.Builder.Mob` have specialized access. **151 nested
  types** appear as callback contracts. A callback argument alone does
  not provide a standalone constructor or implementation.
- The [event catalog](../crates/fabric-bindings/src/catalog.json) selects
  **162 of 200** public static fields with the exact erased type `Event`.
  Of the 38 remaining, only the server message decorator belongs to a
  module with other event bindings.
  The scan also found **47 methods returning events** (39 static, eight
  instance), including 28 screen methods. These require separate checks
  for instance lifetimes, argument-dependent lookup and re-registration.

The [Rust fixture](../tests/fixtures/lifecycle/src/content.rs) declares
items, blocks, a spawn egg, two mob types, attributes, goals, spawn rules
and client renderers. Minecraft owns item creation and registration.
Fabric supplies the creative tab callback. A feature can expand typed mod
support without increasing the static event count.

## First content slice

Use the [first item](https://docs.fabricmc.net/develop/items/first-item)
and [first entity](https://docs.fabricmc.net/develop/entities/first-entity)
as end-to-end scenarios. Each row needs an ordinary mod with Rust source,
generated JVM glue and resources. Keep registration in the correct loader
phase and client-only types out of common class initialization.

| Rust author needs | Contract to expose | Acceptance evidence |
| --- | --- | --- |
| New item | Minecraft item key, settings, constructor, registry entry, components, creative tab and resources | Obtain and use it, persist a stack, load a saved world and verify the client model |
| New mob | Entity type, factory, generated entity class, synchronized fields, save data, tracking and spawn egg | Summon, track across client and server, save, unload and reload |
| Attributes and AI | Fabric default attribute registration plus Minecraft attribute suppliers, modifiers and goal selectors | Verify default and modified values, goal activation, conflicts, interruption and stop |
| Natural spawning | Biome modification and selectors plus Minecraft placement, frequency, group size and environmental rules | Check both inclusions and exclusions, then exercise natural spawning on a seeded server |
| Entity rendering | Client renderer registration, model layers, render states, textures and animation | Observe the tracked mob after resource reload and reconnect, then start the same JAR on a dedicated server |

Registry lookup, observing a spawn and drawing a frame are distinct from
registering a new item, creating an entity class or installing its renderer.
Minecraft and Fabric Loader supply some of these contracts outside the API
bundle. Include both sides in each acceptance test.

### What the game tests exercise

Run `cargo fabric test -p lifecycle-fixture --client --server` with the pinned API.
The same mod JAR must load on both sides. The test harness uses Java to
inspect the world independently of the Rust bindings.

- [Items and blocks](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ContentTest.java)
  check default settings, custom stacks, item use, stack serialization,
  creative tabs and placed blocks. [Client checks](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ItemClientChecks.java)
  exercise giving items, synchronizing inventory and reloading resources.
  After reopening the save, the client checks the same player's tool and
  damage value, five gems and the picked-up stacks. A Rust callback
  splits the gems into four and one. Both sides must see the split.
- [Mob creation](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobTest.java)
  checks the factory through summon and an egg. The [chunk reload test](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobReload.java)
  verifies that a new instance retains the original identity and Rust data.
  [Behavior checks](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobBehaviorTest.java)
  cover attribute limits, modifiers, target selection and competing goals.
- The mob test checks spawn weights, group limits, excluded biomes and
  placement rules. The [dedicated spawning fixture](../tests/fixtures/lifecycle/natural/README.md)
  replays a weighted plains draw through Minecraft's position routine.
  It verifies rejection on stone, insertion on dirt and Rust initialization.
  An unattended world tick also has to satisfy player distance and mob caps.
  That scenario remains open.
- [Renderer checks](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobRendererChecks.java)
  follow a tracked mob across resource reload and inspect its layer,
  texture, pose and animation. They check the mob again after reconnect.
- [Menu tests](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MenuTest.java)
  check server opening and slots. The [client fixture](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MenuClientChecks.java)
  checks the corresponding screen. [Key mapping checks](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ClientKeyChecks.java)
  cover overlapping keys in different input contexts.

The Linux run at `0d5d515` with the fixture corrections in `b849b37`
passed 12 dedicated cases, the separate spawning control and the client
reconnect scenario. The all-events mod registered all 162 fields on the
client and 101 on the dedicated server. It observed 66 distinct event
callbacks across those two runs. Registration alone leaves many callback
behaviors untested.

## Module backlog

Module names omit the `fabric-` prefix. **Types** counts public top-level
and nested declarations separately. **Reached** counts top-level types with
at least one route in the inventory. **Events** counts catalog fields out of
the public static event fields in the module. The three modules without such
public types need compatibility tests. Keep their internals private.

| Module | Types (top + nested) | Reached | Events | Remaining work or integration test |
| --- | ---: | ---: | ---: | --- |
| `advancement-api-v1` | 3 + 3 | 0 | 0/3 | Advancement builders, load lifecycle and data providers |
| `api-base` | 7 + 2 | 1 | — | Event factories, phases, invokers, tri-state results and custom callbacks |
| `api-lookup-api-v1` | 6 + 6 | 0 | — | Register providers, query block, item and entity APIs, invalidate caches |
| `biome-api-v1` | 10 + 5 | 2 | — | Observe unattended natural ticks, add feature placement and modifier ordering |
| `block-api-v1` | 7 + 3 | 0 | 0/1 | Extend block behavior, fluid flow and inherited state support |
| `block-getter-api-v2` | 2 + 0 | 0 | — | Block render data and safe read-only world views |
| `command-api-v2` | 6 + 0 | 2 | 2/2 | Exercise client and server registration, add typed suggestions, redirects and forks |
| `content-registries-v0` | 7 + 4 | 0 | — | Flammability, oxidation, path types, vibrations and other vanilla behavior tables |
| `convention-tags-v2` | 11 + 0 | 0 | — | Typed conventional tag keys and membership |
| `crash-report-info-v1` | 0 + 0 | 0 | — | Check crash-report integration and provider visibility on a failing test mod |
| `creative-tab-api-v1` | 4 + 2 | 2 | 1/1 | Cover tab-specific event lookups, display order and item visibility after reload |
| `data-attachment-api-v1` | 6 + 2 | 0 | — | Typed attachments, persistence, copy rules and sync predicates |
| `data-generation-api-v1` | 24 + 14 | 0 | — | Data generator entrypoint, providers, dependency ordering and reproducible packs |
| `debug-api-v1` | 5 + 0 | 0 | — | Debug renderers, values, subscriptions and lifecycle |
| `dimensions-v1` | 1 + 1 | 0 | 0/1 | Dimension transitions, arrival state and player placement |
| `entity-events-v1` | 9 + 32 | 8 | 31/31 | Finish sleep callbacks and verify nullable direction and wake-up positions |
| `events-interaction-v0` | 14 + 13 | 12 | 19/19 | Test player pick, fake player interactions and result ordering |
| `game-rule-api-v1` | 3 + 6 | 0 | — | Register rules, serialize values, visit types and handle changes |
| `item-api-v1` | 16 + 8 | 7 | 7/7 | Verify damage and tooltip decisions, expose component builders and use on blocks |
| `key-mapping-api-v1` | 2 + 0 | 2 | — | Exercise rebinding, modifier chords and runtime input context changes |
| `lifecycle-events-v1` | 14 + 39 | 13 | 39/39 | Exercise all fields in-game, including chunk generation and independent world lifetimes |
| `loot-api-v3` | 4 + 4 | 0 | 0/4 | Loot table builders, pools, replacement and modification order |
| `menu-api-v1` | 3 + 1 | 2 | — | Expand menu payloads, slot policies, synchronization and third-party factories |
| `message-api-v1` | 4 + 30 | 3 | 30/31 | Server decorators, signed messages, priority and cancellation across mods |
| `mod-protocol-api-v1` | 4 + 0 | 0 | — | Declare protocols and check optional peer support and versions |
| `model-loading-api-v1` | 16 + 19 | 0 | — | Model resolvers, extra models, baking, reload and model modifiers |
| `networking-api-v1` | 25 + 43 | 14 | 30/30 | Typed login and configuration protocols, client payload codecs and tracking |
| `object-builder-api-v1` | 9 + 7 | 2 | 1/1 | Expand builder options, block entity synchronization and interaction with other mods |
| `particles-v1` | 6 + 2 | 0 | 0/1 | Particle types, payloads, factories, sprites and render phases |
| `permission-api-v1` | 6 + 4 | 1 | 0/2 | Permission nodes, contexts, providers, defaults and events |
| `recipe-api-v1` | 9 + 0 | 0 | 0/1 | Recipes, custom ingredients, displays, sync and recipe manager extensions |
| `registry-sync-v0` | 10 + 2 | 0 | 0/1 | Static and dynamic registry declarations, sync and remapping |
| `renderer-api-v1` | 29 + 0 | 1 | — | Renderer interoperability, mesh builders, quad transforms, materials and lighting |
| `renderer-indigo` | 0 + 0 | 0 | — | Exercise a custom model with the default renderer and a compatible alternate renderer |
| `rendering-fluids-v1` | 3 + 1 | 0 | — | Fluid render handlers, colors, sprites and reload |
| `rendering-v1` | 38 + 29 | 0 | 0/22 | Render state, model layers, entities, blocks, items, overlays and world passes |
| `resource-conditions-api-v1` | 4 + 1 | 0 | — | Typed pack conditions, overlay metadata and conditional content |
| `resource-loader-v0` | 7 + 0 | 0 | — | Legacy pack registration, identifiable reload listeners and dependencies |
| `resource-loader-v1` | 8 + 4 | 0 | — | Modern client and data pack loading, resource stores and ordered reload |
| `screen-api-v1` | 4 + 30 | 2 | 2/2 | Per-screen input and render callbacks, screen consumers and widget lifecycle |
| `serialization-api-v1` | 3 + 0 | 0 | — | Typed codecs, registry-aware value input and output and error handling |
| `sound-api-v1` | 1 + 0 | 0 | — | Sound registration, playback and instance behavior |
| `tag-api-v1` | 2 + 0 | 0 | — | Tag creation, client resolution and reload invalidation |
| `transfer-api-v1` | 39 + 5 | 1 | 0/1 | Resource variants, storage discovery, nested transactions, rollback and commit |
| `transitive-access-wideners-v1` | 0 + 0 | 0 | — | Check widened Minecraft members on the packaged classpath, including dedicated servers |

## Event gaps by owner

These are fields outside the generated registration catalog at the baseline.
Check the handwritten routes before adding a new adapter. Preserve one
subscription per event per mod, decision order and each invoker's continuation
rule. Choose separate Rust types for events with distinct result semantics.

| Module | Owner | Fields outside catalog |
| --- | --- | --- |
| `advancement-api-v1` | `AdvancementEvents` | `ALL_LOADED`, `MODIFY`, `REPLACE` |
| `block-api-v1` | `FluidFlowEvents` | `ALLOW` |
| `dimensions-v1` | `DimensionEvents` | `MODIFY_ATTRIBUTES` |
| `loot-api-v3` | `LootTableEvents` | `ALL_LOADED`, `MODIFY`, `MODIFY_DROPS`, `REPLACE` |
| `message-api-v1` | `ServerMessageDecoratorEvent` | `EVENT` |
| `particles-v1` | `ParticleRenderEvents` | `ALLOW_TERRAIN_PARTICLE_TINT` |
| `permission-api-v1` | `PermissionEvents` | `ON_REQUEST`, `PREPARE_OFFLINE_PLAYER` |
| `recipe-api-v1` | `ClientRecipeSynchronizedEvent` | `EVENT` |
| `registry-sync-v0` | `DynamicRegistrySetupCallback` | `EVENT` |
| `rendering-v1` | `BuiltInBlockModelsCallback` | `EVENT` |
| `rendering-v1` | `ClientTooltipComponentCallback` | `EVENT` |
| `rendering-v1` | `ExtractItemDecorationsCallback` | `EVENT` |
| `rendering-v1` | `InvalidateRenderStateCallback` | `EVENT` |
| `rendering-v1` | `LevelExtractionEvents` | `AFTER_BLOCK_OUTLINE_EXTRACTION`, `END_EXTRACTION` |
| `rendering-v1` | `LevelRenderEvents` | `AFTER_BLOCK_OUTLINE_EXTRACTION`, `AFTER_OPAQUE_TERRAIN`, `AFTER_RENDER_PASS`, `AFTER_SOLID_FEATURES`, `AFTER_TRANSLUCENT_FEATURES`, `AFTER_TRANSLUCENT_TERRAIN`, `BEFORE_BLOCK_OUTLINE`, `BEFORE_GIZMOS`, `BEFORE_RENDER_PASS`, `BEFORE_TRANSLUCENT_TERRAIN`, `COLLECT_SUBMITS`, `END_EXTRACTION`, `END_MAIN`, `START_MAIN` |
| `rendering-v1` | `LivingEntityFeatureRenderEvents` | `ALLOW_CAPE_RENDER` |
| `rendering-v1` | `LivingEntityRenderLayerRegistrationCallback` | `EVENT` |
| `transfer-api-v1` | `FluidStorage` | `GENERAL_COMBINED_PROVIDER` |

## Inspect the current bindings

Run `cargo fabric coverage --events` to compare the generated registration
catalog in this CLI with the verified Fabric API bundle. Add `--json` to see
all public types in each module, including those without events. With the
bundle cached, `cargo fabric --offline coverage --events --json` needs no
game download, JDK or Gradle.

Under each type, `fields` maps a static event name to its generated numeric
identifier or `null` for a missing binding. Zero is a valid identifier.
`methods` distinguishes static and instance methods by full JVM signature.
An event method may return a different event for each target. It requires
separate adapter and lifetime tests. Public type counts establish the scope
of this inventory. They say nothing about constructor, callback, method or
in-game behavior coverage on their own.

### Check a method, field or constructor

Use `cargo fabric coverage --fabric` for the public declarations in each
module. Add `--json` for a searchable inventory. This scan shares the
static translation cache with packaging, so an offline run needs the
verified Fabric bundle, Minecraft client and Loader. Neither coverage
mode starts a JVM or runs mod code.

At `0d5d515`, the scanner finds **3,268 public declarations** across
713 types. That includes 1,100 fields, 52 constructors and 2,116 methods.
The method count includes 82 compiler-generated bridges. Direct bindings
match 173 declarations by owner, name and descriptor. These are 162 event
fields, eight methods on typed views and three translated static functions.
The remaining 3,095 declarations include both missing APIs and contracts
implemented by specialized adapters. Use this set to plan bindings and
consumer tests, never as a percentage of mod compatibility.

In the JSON, look up the module and binary class name under `modules`.
Use the class that declares the member. Constructors use `<init>`.
Read `name` and `descriptor` together, including the return type.
`signature` carries optional generic information. The raw JVM access
bits, superclass and implemented interfaces remain available to inspect
inheritance and extension contracts. The report retains synthetic methods
and bridge methods since existing Java mods can link against those
descriptors.

Each member has a `bindings` array of exact keys. A declaration with
several keys contributes once to the bound count.

| Key prefix | Generated access |
| --- | --- |
| `event.` | Registration for a static event field |
| `method.` | A selected method or field on a typed view |
| `static.` | A translated static function callable from Rust |

For instance, look up `PacketSender` under `fabric-networking-api-v1`.
Its `disconnect` method takes a Minecraft `Component` and returns void.
Check its Rust signature with `cargo fabric api PacketSender`. Another
overload of the same Java name would need separate coverage.

An empty array means the generator has no direct binding for that exact
declaration. Check the specialized adapters in the table above before
adding a new one. A callback argument can carry a type without exposing
any constructor or method. A registration or translated utility covers
only that operation. Protected subclass hooks, external mods, Loader and
Minecraft itself require their own inventories and integration tests.

## How to refresh the inventory

The baseline is `0d5d515` and Fabric API `0.170.1+26.4.1`. Changes after this
revision need their own evidence. The [managed manifest](../versions/26.4.1-tools.json)
pins the [bundle](https://maven.fabricmc.net/net/fabricmc/fabric-api/fabric-api/0.170.1+26.4.1/fabric-api-0.170.1+26.4.1.jar)
with SHA-256 `f12968c58ba86ada3840f3cab59db7e695974498b7aa85f7b8c759201a1f977b`.

1. Read the nested JARs declared in the bundle's `fabric.mod.json`. Use
   module identifiers from each nested manifest. Inspect class headers,
   enclosing types and JVM descriptors. Exclude implementation and mixin
   packages, anonymous classes and package metadata. Count public types once
   per binary name.
2. Compare the public static fields of erased type
   `Lnet/fabricmc/fabric/api/event/Event;` to catalog owner, field and module.
   Count event-returning methods by full descriptor separately. Include
   overloaded and instance methods.
3. Compare [projected classes](../versions/26.4.1.json), translated functions
   and handwritten framework adapters by owner. Do not count a compatibility
   shim in one example as a reusable framework API. Check for unbound fields
   on partially mapped owners and record methods injected into Minecraft
   classes even if a companion interface is present.
4. Track the separate Fabric client and server GameTest modules, Loader,
   Minecraft registries, abstract classes, mixins, resources and other
   mods' public interfaces outside the 45-module denominator. Test both
   sides using the [Linux matrix](testing.md). Record new parity evidence
   before checking off a feature.

Counts describe linkage opportunities. A version can cover every public
type and still miss behavior needed by a particular mod. Require differential
tests against a Java consumer, a Rust-only implementation and a second mod
using the contract before declaring a family complete.
