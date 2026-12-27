# Fabric API coverage for Minecraft 26.4.1

This is the starting inventory for [full typed mod support](../TODO.md#full-fabric-api-coverage).
A Rust-only mod should be able to declare content, implement behavior and
exchange data with existing Java mods. Generated JVM adapters may implement
the contracts that Minecraft or other mods must call.

## Baseline reach

The [pinned Fabric API](../versions/26.4.1.properties) contains 45 nested
modules. Of these, 42 expose public types under `net.fabricmc.fabric.api`.
The scan found **391 public top-level types and 322 public nested types**.
It includes only nested types with public enclosing types.

- **44 top-level types** have at least one generated route. These comprise
  39 event owners, two typed views and three owners of individual translated
  static methods. A route covers only the listed operations.
- **Five more** have specialized access through server command registration,
  permission checks, payload registration, server play networking or the
  options screen. See the [commands adapter](../java/bridge/ServerCommands.java.in)
  and [screen integration](../java/bridge/client/OptionsPage.java.in).
- **342 top-level types** have no identified direct route in this inventory.
  108 nested types appear as callback contracts. A callback argument does
  not by itself provide a standalone constructor or implementation.
- The [event catalog](../crates/fabric-bindings/src/catalog.json) selects
  **115 of 200** public static fields with the exact erased type `Event`.
  Of the 85 outside it, 37 are in modules already selected for events.
  Some have specialized support, including server command registration.
  There are also **47 methods returning events**, including factories and
  28 screen methods. These require separate coverage for instance lifetimes,
  argument-dependent lookup and safe re-registration.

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
| `biome-api-v1` | 10 + 5 | 0 | — | Biome selectors, spawn lists, feature placement and modifier ordering |
| `block-api-v1` | 7 + 3 | 0 | 0/1 | Custom block behavior, fluid flow and inherited state extensions |
| `block-getter-api-v2` | 2 + 0 | 0 | — | Block render data and safe read-only world views |
| `command-api-v2` | 6 + 0 | 1 | 0/2 | Client commands and general Brigadier trees, suggestions and redirects |
| `content-registries-v0` | 7 + 4 | 0 | — | Flammability, oxidation, path types, vibrations and other vanilla behavior tables |
| `convention-tags-v2` | 11 + 0 | 0 | — | Typed conventional tag keys and membership |
| `crash-report-info-v1` | 0 + 0 | 0 | — | Check crash-report integration and provider visibility on a failing test mod |
| `creative-tab-api-v1` | 4 + 2 | 0 | 0/1 | Add tabs, populate entries and control order and visibility |
| `data-attachment-api-v1` | 6 + 2 | 0 | — | Typed attachments, persistence, copy rules and sync predicates |
| `data-generation-api-v1` | 24 + 14 | 0 | — | Data generator entrypoint, providers, dependency ordering and reproducible packs |
| `debug-api-v1` | 5 + 0 | 0 | — | Debug renderers, values, subscriptions and lifecycle |
| `dimensions-v1` | 1 + 1 | 0 | 0/1 | Dimension transitions, arrival state and player placement |
| `entity-events-v1` | 9 + 32 | 7 | 21/31 | Missing equipment, living entity and player callbacks with ordering and cancellation |
| `events-interaction-v0` | 14 + 13 | 11 | 17/19 | Additional player interactions, fake player use and return semantics |
| `game-rule-api-v1` | 3 + 6 | 0 | — | Register rules, serialize values, visit types and handle changes |
| `item-api-v1` | 16 + 8 | 0 | 0/7 | Custom items, use, damage, tooltips, components and transformations |
| `key-mapping-api-v1` | 2 + 0 | 0 | — | Register bindings, input context, conflicts and rebinding |
| `lifecycle-events-v1` | 14 + 39 | 13 | 38/39 | Chunk generation and remaining lifecycle semantics |
| `loot-api-v3` | 4 + 4 | 0 | 0/4 | Loot table builders, pools, replacement and modification order |
| `menu-api-v1` | 3 + 1 | 0 | — | Server menu opening, typed payloads, slots and client state sync |
| `message-api-v1` | 4 + 30 | 3 | 22/31 | Remaining client and server filters, decorators, signed messages and ordering |
| `mod-protocol-api-v1` | 4 + 0 | 0 | — | Declare protocols and check optional peer support and versions |
| `model-loading-api-v1` | 16 + 19 | 0 | — | Model resolvers, extra models, baking, reload and model modifiers |
| `networking-api-v1` | 25 + 43 | 8 | 15/30 | Login and configuration, client send and receive, typed payload codecs and tracking |
| `object-builder-api-v1` | 9 + 7 | 0 | 0/1 | Default attributes, custom entity data and type and block entity builders |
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
| `command-api-v2` | `ClientCommandRegistrationCallback` | `EVENT` |
| `command-api-v2` | `CommandRegistrationCallback` | `EVENT` |
| `creative-tab-api-v1` | `CreativeModeTabEvents` | `MODIFY_OUTPUT_ALL` |
| `dimensions-v1` | `DimensionEvents` | `MODIFY_ATTRIBUTES` |
| `entity-events-v1` | `EntityElytraEvents` | `ALLOW`, `CUSTOM` |
| `entity-events-v1` | `EntitySleepEvents` | `ALLOW_BED`, `ALLOW_NEARBY_MONSTERS`, `ALLOW_SLEEPING`, `MODIFY_SLEEPING_DIRECTION`, `MODIFY_WAKE_UP_POSITION`, `SET_BED_OCCUPATION_STATE` |
| `entity-events-v1` | `ServerLivingEntityEvents` | `MOB_CONVERSION` |
| `entity-events-v1` | `ServerPlayerEvents` | `ALLOW_DEATH` |
| `events-interaction-v0` | `PlayerPickItemEvents` | `BLOCK`, `ENTITY` |
| `item-api-v1` | `BlockTransformerEvents` | `MODIFY` |
| `item-api-v1` | `DefaultItemComponentEvents` | `MODIFY` |
| `item-api-v1` | `EnchantmentEvents` | `ALLOW_ENCHANTING`, `MODIFY`, `MODIFY_WITH_LOOKUP` |
| `item-api-v1` | `ItemClickBehaviorCallback` | `EVENT` |
| `item-api-v1` | `ItemTooltipCallback` | `EVENT` |
| `lifecycle-events-v1` | `ServerChunkEvents` | `CHUNK_GENERATE` |
| `loot-api-v3` | `LootTableEvents` | `ALL_LOADED`, `MODIFY`, `MODIFY_DROPS`, `REPLACE` |
| `message-api-v1` | `ClientReceiveMessageEvents` | `ALLOW_CHAT`, `CHAT`, `CHAT_CANCELED`, `MODIFY_GAME`, `MODIFY_SUBTITLE`, `MODIFY_TITLE` |
| `message-api-v1` | `ClientSendMessageEvents` | `MODIFY_CHAT`, `MODIFY_COMMAND` |
| `message-api-v1` | `ServerMessageDecoratorEvent` | `EVENT` |
| `networking-api-v1` | `ClientConfigurationConnectionEvents` | `READY` |
| `networking-api-v1` | `ClientLoginConnectionEvents` | `DISCONNECT`, `INIT`, `QUERY_START` |
| `networking-api-v1` | `ClientboundConfigurationChannelEvents` | `REGISTER`, `UNREGISTER` |
| `networking-api-v1` | `ClientboundPlayChannelEvents` | `REGISTER`, `UNREGISTER` |
| `networking-api-v1` | `ServerLoginConnectionEvents` | `DISCONNECT`, `INIT`, `QUERY_START` |
| `networking-api-v1` | `ServerboundConfigurationChannelEvents` | `REGISTER`, `UNREGISTER` |
| `networking-api-v1` | `ServerboundPlayChannelEvents` | `REGISTER`, `UNREGISTER` |
| `object-builder-api-v1` | `FabricDefaultAttributeRegistry` | `MODIFY` |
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

## How to refresh the inventory

The baseline is `30c6ec6` and Fabric API `0.170.1+26.4.1`. Changes after this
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
