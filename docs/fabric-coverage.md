# Fabric API coverage for Minecraft 26.4.1

This is the public API inventory for [full typed mod support](../TODO.md#full-fabric-api-coverage).
A Rust-only mod should be able to declare content, implement behavior and
exchange data with existing Java mods. Generated JVM adapters may implement
the contracts that Minecraft or other mods must call.

## What Rust can call

The [pinned Fabric API](../versions/26.4.1.properties) contains 45 nested
modules. Of these, 42 expose public types under `net.fabricmc.fabric.api`.
The scan found **391 public top-level types and 322 public nested types**.
It includes only nested types with public enclosing types.

The two [coverage reports](#inspect-the-current-bindings) measure different
things. At `7f3728d` the results are as follows.

- **200 of 200 static event fields** have a registration. There are **198
  distinct callbacks** on 74 declaring types. Two deprecated rendering
  fields share a listener list with their replacements. Registering for
  an event does not imply full access to its arguments or result types.
- **47 methods return events**. Their receiver or arguments choose the
  event. The [method inventory](#methods-returning-events) lists them
  separately, including 28 per-screen callbacks.
- **216 of 3,268 public declarations** have an exact binding key, including
  those 200 fields. The keys reach 84 types in 22 modules. The other
  declarations include callback interfaces, constants, specialized
  adapters and missing bindings. Check [the full report](#check-a-method-field-or-constructor)
  before choosing which API to add.

Some operations use generated adapters instead of individual public
members. Examples include [server commands](../java/bridge/ServerCommands.java.in),
[screen integration](../java/bridge/client/OptionsPage.java.in),
[permissions](../tests/fixtures/lifecycle/src/permissions.rs),
[menus and key mappings](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests)
and [content](../java/bridge/content). These need tests of the whole
operation, including callback order, persistence, side and lifetime.
For example, a mod can register a block lookup and return integers for
its own block types. It still needs a distinct API to accept arbitrary
Java payloads or provide a fallback for blocks from other mods.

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
  The [ambient fixture](../tests/fixtures/lifecycle/ambient/README.md)
  observes normal server ticks with and without an eligible player.
  It requires both a vanilla animal and the Rust glider in the same
  population, a full interval blocked by the mob cap and new births after
  capacity is released. The two fixtures test different conditions.
- [Renderer checks](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MobRendererChecks.java)
  follow a tracked mob across resource reload and inspect its layer,
  texture, pose and animation. They check the mob again after reconnect.
- [Menu tests](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MenuTest.java)
  check server opening and slots. The [client fixture](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/MenuClientChecks.java)
  checks the corresponding screen. [Key mapping checks](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/ClientKeyChecks.java)
  cover overlapping keys in different input contexts.

On Linux the dedicated lifecycle mod at `7f3728d` passed 16 GameTests,
including permission requests and game rule changes. Across the client
and dedicated [all-events fixture](../tests/fixtures/all-events) runs
we registered 198 distinct callbacks. Of those, **90 were invoked**. The
client observed 88 and the dedicated server 33, including 31 common to
both. The remaining 108 need live triggers. These numbers count a first
invocation, not every return path or side. In a separate instrumented
client run, 153 invocations of the two aliased rendering events produced
153 native calls and 306 Rust listener calls.

## Module backlog

Module names omit the `fabric-` prefix. **Types** separates top-level and
nested types. **Direct** counts public declarations with an exact binding
key over all declared fields, methods and constructors. **Events** is the
static event field subset. A dash means the denominator is zero. The
three modules with no public types still need compatibility tests.

| Module | Types (top + nested) | Direct | Events | Remaining work or integration test |
| --- | ---: | ---: | ---: | --- |
| `advancement-api-v1` | 3 + 3 | 3/24 | 3/3 | Build criteria and rewards, test replacement order and reload |
| `api-base` | 7 + 2 | 1/81 | — | Event factories, phases, invokers, tri-state results and custom callbacks |
| `api-lookup-api-v1` | 6 + 6 | 0/50 | — | Extend typed block lookups to item and entity providers, handle invalidation |
| `biome-api-v1` | 10 + 5 | 0/128 | — | Feature placement, spawn costs and ordering across biome modifiers |
| `block-api-v1` | 7 + 3 | 1/33 | 1/1 | Exercise fluid vetoes with multiple mods and inherited block state |
| `block-getter-api-v2` | 2 + 0 | 0/4 | — | Block render data and safe read-only world views |
| `command-api-v2` | 6 + 0 | 2/22 | 2/2 | Exercise client and server registration, add typed suggestions, redirects and forks |
| `content-registries-v0` | 7 + 4 | 0/37 | — | Flammability, oxidation, path types, vibrations and other vanilla behavior tables |
| `convention-tags-v2` | 11 + 0 | 0/668 | — | Typed conventional tag keys and membership |
| `crash-report-info-v1` | 0 + 0 | — | — | Check crash-report integration and provider visibility on a failing test mod |
| `creative-tab-api-v1` | 4 + 2 | 6/44 | 1/1 | Custom tabs, visibility, display order and reload |
| `data-attachment-api-v1` | 6 + 2 | 0/35 | — | Extend attachment codecs, cross-player sync and per-target updates |
| `data-generation-api-v1` | 24 + 14 | 0/153 | — | Data generator entrypoint, providers, dependency ordering and reproducible packs |
| `debug-api-v1` | 5 + 0 | 0/11 | — | Debug renderers, values, subscriptions and lifecycle |
| `dimensions-v1` | 1 + 1 | 1/3 | 1/1 | Change dimension attributes and verify arrival state across travel |
| `entity-events-v1` | 9 + 32 | 32/68 | 31/31 | Finish sleep callbacks and verify nullable direction and wake-up positions |
| `events-interaction-v0` | 14 + 13 | 19/53 | 19/19 | Test player pick, fake player interactions and result ordering |
| `game-rule-api-v1` | 3 + 6 | 0/67 | — | Custom rule types, visitors, serialization and cross-mod callbacks |
| `item-api-v1` | 16 + 8 | 8/114 | 7/7 | Verify damage and tooltip decisions, expose component builders and use on blocks |
| `key-mapping-api-v1` | 2 + 0 | 0/13 | — | Exercise rebinding, modifier chords and runtime input context changes |
| `lifecycle-events-v1` | 14 + 39 | 39/80 | 39/39 | Exercise all fields in-game, including chunk generation and independent world lifetimes |
| `loot-api-v3` | 4 + 4 | 4/28 | 4/4 | Build pools, edit live drops and verify reload and replacement order |
| `menu-api-v1` | 3 + 1 | 0/7 | — | Expand menu payloads, slot policies, synchronization and third-party factories |
| `message-api-v1` | 4 + 30 | 31/63 | 31/31 | Exercise chained server decorators, signed messages and cross-mod cancellation |
| `mod-protocol-api-v1` | 4 + 0 | 0/18 | — | Declare protocols and check optional peer support and versions |
| `model-loading-api-v1` | 16 + 19 | 0/89 | — | Model resolvers, extra models, baking, reload and model modifiers |
| `networking-api-v1` | 25 + 43 | 31/210 | 30/30 | Typed login and configuration protocols, client payload codecs and tracking |
| `object-builder-api-v1` | 9 + 7 | 1/57 | 1/1 | Expand builder options, block entity synchronization and interaction with other mods |
| `particles-v1` | 6 + 2 | 1/23 | 1/1 | Particle types, payloads, factories, sprites and render phases |
| `permission-api-v1` | 6 + 4 | 2/57 | 2/2 | Check custom codecs, provider precedence and offline resolution across mods |
| `recipe-api-v1` | 9 + 0 | 1/35 | 1/1 | Custom ingredients, displays, manager extensions and resynchronization |
| `registry-sync-v0` | 10 + 2 | 2/47 | 1/1 | Dynamic entries, per-registry events, remapping and client sync |
| `renderer-api-v1` | 29 + 0 | 1/252 | — | Renderer interoperability, mesh builders, quad transforms, materials and lighting |
| `renderer-indigo` | 0 + 0 | — | — | Exercise a custom model with the default renderer and a compatible alternate renderer |
| `rendering-fluids-v1` | 3 + 1 | 0/9 | — | Fluid render handlers, colors, sprites and reload |
| `rendering-v1` | 38 + 29 | 26/189 | 22/22 | Verify pass ordering, overlays, additional entity and block renderers |
| `resource-conditions-api-v1` | 4 + 1 | 0/38 | — | Typed pack conditions, overlay metadata and conditional content |
| `resource-loader-v0` | 7 + 0 | 0/28 | — | Legacy pack registration, identifiable reload listeners and dependencies |
| `resource-loader-v1` | 8 + 4 | 0/47 | — | Modern client and data pack loading, resource stores and ordered reload |
| `screen-api-v1` | 4 + 30 | 2/63 | 2/2 | Per-screen input and render callbacks, screen consumers and widget lifecycle |
| `serialization-api-v1` | 3 + 0 | 0/8 | — | Typed codecs, registry-aware value input and output and error handling |
| `sound-api-v1` | 1 + 0 | 0/2 | — | Sound registration, playback and instance behavior |
| `tag-api-v1` | 2 + 0 | 0/5 | — | Tag creation, client resolution and reload invalidation |
| `transfer-api-v1` | 39 + 5 | 2/305 | 1/1 | Mixed-item storage, nested transactions, rollback and third-party handlers |
| `transitive-access-wideners-v1` | 0 + 0 | — | — | Check widened Minecraft members on the packaged classpath, including dedicated servers |

## Methods returning events

Keep receiver lifetimes and argument identity in the adapter. Installing
one listener on a global event cannot handle per-screen or per-registry
callbacks. Counts include overloads. The JSON preserves JVM descriptors.

| Module | Declaring type | Receiver | Methods | Names |
| --- | --- | --- | ---: | --- |
| `api-base` | `EventFactory` | static | 6 | `create` × 3, `createArrayBacked` × 2, `createWithPhases` |
| `creative-tab-api-v1` | `CreativeModeTabEvents` | static | 1 | `modifyOutputEvent` |
| `data-attachment-api-v1` | `AttachmentTarget` | instance | 1 | `onAttachedSet` |
| `game-rule-api-v1` | `GameRuleEvents` | static | 1 | `changeCallback` |
| `model-loading-api-v1` | `ModelLoadingPlugin$Context` | instance | 7 | `modifyBlockModelAfterBake`, `modifyBlockModelBeforeBake`, `modifyBlockModelOnLoad`, `modifyItemModelAfterBake`, `modifyItemModelBeforeBake`, `modifyItemModelOnLoad`, `modifyModelOnLoad` |
| `registry-sync-v0` | `RegistryEntryAddedCallback` | static | 1 | `event` |
| `registry-sync-v0` | `RegistryIdRemapCallback` | static | 1 | `event` |
| `screen-api-v1` | `ScreenEvents` | static | 7 | `afterBackground`, `afterExtract`, `afterForeground`, `afterTick`, `beforeExtract`, `beforeTick`, `remove` |
| `screen-api-v1` | `ScreenKeyboardEvents` | static | 9 | `afterCharType`, `afterKeyPress`, `afterKeyRelease`, `allowCharType`, `allowKeyPress`, `allowKeyRelease`, `beforeCharType`, `beforeKeyPress`, `beforeKeyRelease` |
| `screen-api-v1` | `ScreenMouseEvents` | static | 12 | `afterMouseClick`, `afterMouseDrag`, `afterMouseRelease`, `afterMouseScroll`, `allowMouseClick`, `allowMouseDrag`, `allowMouseRelease`, `allowMouseScroll`, `beforeMouseClick`, `beforeMouseDrag`, `beforeMouseRelease`, `beforeMouseScroll` |
| `transfer-api-v1` | `FluidStorage` | static | 1 | `combinedItemApiProvider` |

Two paths already use these methods for a specific operation.
[Creative tabs](../java/bridge/content/ContentItems.java.in) group items
by tab before registering the output modifier. [Game rules](../java/bridge/content/ContentRules.java.in)
register change callbacks for declared rules. Those operations do not
expose an arbitrary event factory to Rust.

For screens, test initial attachment, resizing, reinitialization, removal,
keyboard focus, consumption and cancellation. For model modifiers, verify
the pre-bake and post-bake contexts on every reload. For registry,
attachment and fluid providers, test distinct keys, object replacement
and server isolation. For custom events, verify empty invokers, listener
order and phases with a Java consumer.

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

The distribution declares 1,100 public fields, 52 constructors and 2,116
methods, including 82 compiler-generated bridges. The 216 exact matches
comprise 200 event fields, 13 view methods and three translated static
functions. Seventeen view keys match those 13 methods because five views
expose the same `AbstractLevelRenderContext.levelState` declaration.
Treat the remaining 3,052 declarations as a work list. A method count
cannot predict compatibility with any particular mod.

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

The baseline is `7f3728d` and Fabric API `0.170.1+26.4.1`. Changes after this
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
