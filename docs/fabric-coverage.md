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

The [coverage reports](#inspect-the-current-bindings) distinguish
registration, member lookup and behavior. The pinned inventory has
**200 public static event fields**, all with bindings. The fields belong to
74 declaring types and yield **198 distinct callbacks** because two
deprecated rendering fields share listener lists with their replacements.

**36 of 47 methods returning events** have numbered catalog registrations.
They add 28 per-screen callbacks, seven model stages and the per-item fluid
provider. Together with the field bindings that gives **234 callback IDs**.
The [other 11 methods](#methods-returning-events) have specialized adapters.
Six publish events for Java consumers. Five are tied to a particular
registry, rule, creative tab or attachment.
A registration does not establish that all arguments and results are
available as typed Rust values.

At `48312e3`, **918 of 3,268 public declarations** have an exact
binding key. They reach 98 declaring types in 24 modules. The other
2,350 include callback interfaces, constants, specialized adapters and
missing bindings. Use [the member report](#check-a-method-field-or-constructor)
to check an overload.

Some operations use generated adapters instead of individual public
members. Examples include [server commands](../java/bridge/ServerCommands.java.in),
[screen integration](../java/bridge/client/OptionsPage.java.in),
[permissions](../tests/fixtures/lifecycle/src/permissions.rs),
[menus and key mappings](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests)
and [content](../java/bridge/content). These need tests of the whole
operation, including callback order, persistence, side and lifetime.
For example, a mod can register an integer lookup for its own block or
entity and [supply fallbacks](transfers.md#supply-a-fallback-for-another-mods-type)
for named types from other mods. Arbitrary Java payloads still need a
distinct API.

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

At `fc5293a3` the dedicated lifecycle fixture passed all 23 Linux
GameTests. The client saved and reopened the custom dimension. The
GameTest server uses a fixed dimension set, so its quarry check decodes
the active pack entry against its registry instead. The two aliased
rendering events produced 233 native calls and 466 Rust callbacks on the
client. Those are calls across frames, independent of the distinct ID
counts below.

### Which callbacks fired?

The Linux [all-events GameTest](testing.md) used the `ef21f452` release
and an expanded test mod. Run the client test with
`RUST_FABRIC_NETWORK_EVENTS=loopback` to exercise both stages. One client
JVM recorded a first invocation for **all 234 numbered callback IDs**.
The integrated world reached 225. Failed login and configuration attempts,
a successful connection and channel removal added nine over loopback.

The integrated stage includes explicit probes. Direct Fabric invokers and
lookups exercised 69 IDs, including 65 first observations. Five passes
through 21 screen inputs produced 105 native entries. These groups overlap
with other activity. A first invocation establishes that the listener ran.
Comparing its decisions and side effects with Java requires separate tests.

The earlier [all-events fixture](../tests/fixtures/all-events) at `256866ab`
registered all 234 callback IDs. Each side logged the first invocation
of each ID. This is a regression baseline for one workload.

| Observation | Unique IDs |
| --- | ---: |
| Client including the integrated server | 123 |
| Dedicated server | 33 |
| Both | 31 |
| Either | 125 |
| No trigger in this run | 109 |

The client observed all seven model-loading modifiers and all 28 screen
factories. Seven screen callbacks fired during normal screen activity. The
other 21 used explicit input invocations in the live client. Five passes
produced 105 native entries for those 21 IDs. Count the IDs once, and keep
explicit invocations separate from ordinary play. A neutral listener also
cannot prove cancellation, mutation or continuation behavior. Use the
specialized fixtures for those cases.

## Module backlog

Module names omit the `fabric-` prefix. **Types** separates top-level and
nested types. **Direct** counts public declarations with an exact binding
key over all declared fields, methods and constructors. **Event fields**
and **Event methods** count exact catalog matches over public static
event fields and methods returning events, respectively. A dash means
the denominator is zero. Modules without public types still need
integration checks.

| Module | Types (top + nested) | Direct | Event fields | Event methods | Remaining work or integration test |
| --- | ---: | ---: | ---: | ---: | --- |
| `advancement-api-v1` | 3 + 3 | 6/24 | 3/3 | — | Extend replacement checks to typed criteria, display objects, rewards and multi-mod reloads |
| `api-base` | 7 + 2 | 1/81 | — | 0/6 | Java consumer compatibility, custom invokers, phase constraints and tri-state conversions |
| `api-lookup-api-v1` | 6 + 6 | 0/50 | — | — | Item providers, arbitrary result types and cached lookup invalidation |
| `biome-api-v1` | 10 + 5 | 0/128 | — | — | Configured and placed features, spawn costs and ordering across biome modifiers |
| `block-api-v1` | 7 + 3 | 1/33 | 1/1 | — | Cross-mod fluid decisions, block state inheritance and support checks |
| `block-getter-api-v2` | 2 + 0 | 0/4 | — | — | Block render data and safe read-only world views |
| `command-api-v2` | 6 + 0 | 2/22 | 2/2 | — | Exercise client and server registration, add typed suggestions, redirects and forks |
| `content-registries-v0` | 7 + 4 | 0/37 | — | — | Flammability, oxidation, path types, vibrations and other vanilla behavior tables |
| `convention-tags-v2` | 11 + 0 | 662/668 | — | — | Test typed tag lookups across registries, translations and invalidation after reload |
| `crash-report-info-v1` | 0 + 0 | — | — | — | Check crash-report integration and provider visibility on a failing test mod |
| `creative-tab-api-v1` | 4 + 2 | 6/44 | 1/1 | 0/1 | Custom tabs, visibility, display order and reload |
| `data-attachment-api-v1` | 6 + 2 | 0/35 | — | 0/1 | Per-target callbacks, codec replacement, copy on death and synchronization to other players |
| `data-generation-api-v1` | 24 + 14 | 0/153 | — | — | Data generator entrypoint, providers, dependency ordering and reproducible packs |
| `debug-api-v1` | 5 + 0 | 0/11 | — | — | Debug renderers, values, subscriptions and lifecycle |
| `dimensions-v1` | 1 + 1 | 1/3 | 1/1 | — | Change dimension attributes and verify arrival state across travel |
| `entity-events-v1` | 9 + 32 | 32/68 | 31/31 | — | Finish sleep callbacks and verify nullable direction and wake-up positions |
| `events-interaction-v0` | 14 + 13 | 19/53 | 19/19 | — | Test player pick, fake player interactions and result ordering |
| `game-rule-api-v1` | 3 + 6 | 0/67 | — | 0/1 | Custom rule types, visitors, serialization and cross-mod callbacks |
| `item-api-v1` | 16 + 8 | 8/114 | 7/7 | — | Custom component types and codecs, tooltip order and use on blocks |
| `key-mapping-api-v1` | 2 + 0 | 0/13 | — | — | Exercise rebinding, modifier chords and runtime input context changes |
| `lifecycle-events-v1` | 14 + 39 | 39/80 | 39/39 | — | Exercise all fields in-game, including chunk generation and independent world lifetimes |
| `loot-api-v3` | 4 + 4 | 5/28 | 4/4 | — | Build pools and conditions and compare modded table replacement across reload |
| `menu-api-v1` | 3 + 1 | 0/7 | — | — | Expand menu payloads, slot policies, synchronization and third-party factories |
| `message-api-v1` | 4 + 30 | 31/63 | 31/31 | — | Exercise chained server decorators, signed messages and cross-mod cancellation |
| `mod-protocol-api-v1` | 4 + 0 | 0/18 | — | — | [Protocol registration and version queries](mod-protocols.md), optional peers and mixed-version connections |
| `model-loading-api-v1` | 16 + 19 | 7/89 | — | 7/7 | Model resolvers, extra models, replacing arbitrary geometry, modifier phases and bake contexts |
| `networking-api-v1` | 25 + 43 | 31/210 | 30/30 | — | Typed login and configuration protocols, client payload codecs and tracking |
| `object-builder-api-v1` | 9 + 7 | 1/57 | 1/1 | — | Expand builder options, block entity synchronization and interaction with other mods |
| `particles-v1` | 6 + 2 | 1/23 | 1/1 | — | Particle types, payloads, factories, sprites and render phases |
| `permission-api-v1` | 6 + 4 | 2/57 | 2/2 | — | Check custom codecs, provider precedence and offline resolution across mods |
| `recipe-api-v1` | 9 + 0 | 1/35 | 1/1 | — | Custom ingredients, displays, manager extensions and resynchronization |
| `registry-sync-v0` | 10 + 2 | 2/47 | 1/1 | 0/2 | Remap remote numeric IDs, invalidate cached lookups and test other mods’ dynamic entries |
| `renderer-api-v1` | 29 + 0 | 1/252 | — | — | Renderer interoperability, mesh builders, quad transforms, materials and lighting |
| `renderer-indigo` | 0 + 0 | — | — | — | Exercise a custom model with the default renderer and a compatible alternate renderer |
| `rendering-fluids-v1` | 3 + 1 | 0/9 | — | — | Fluid render handlers, colors, sprites and reload |
| `rendering-v1` | 38 + 29 | 26/189 | 22/22 | — | Verify pass ordering, overlays, additional entity and block renderers |
| `resource-conditions-api-v1` | 4 + 1 | 0/38 | — | — | Typed pack conditions, overlay metadata and conditional content |
| `resource-loader-v0` | 7 + 0 | 0/28 | — | — | Legacy pack registration, identifiable reload listeners and dependencies |
| `resource-loader-v1` | 8 + 4 | 0/47 | — | — | Modern client and data pack loading, resource stores and ordered reload |
| `screen-api-v1` | 4 + 30 | 30/63 | 2/2 | 28/28 | Exercise every input callback on multiple screens and check resize, cancellation and removal |
| `serialization-api-v1` | 3 + 0 | 0/8 | — | — | Typed codecs, registry-aware value input and output and error handling |
| `sound-api-v1` | 1 + 0 | 0/2 | — | — | Sound registration, playback and instance behavior |
| `tag-api-v1` | 2 + 0 | 0/5 | — | — | Tag creation, client resolution and reload invalidation |
| `transfer-api-v1` | 39 + 5 | 3/305 | 1/1 | 1/1 | Transactions across items, fluids and custom resources, nested rollback and third-party handlers |
| `transitive-access-wideners-v1` | 0 + 0 | — | — | — | Check widened Minecraft members on the packaged classpath, including dedicated servers |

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

The [screen callbacks](../README.md#events-and-data) attach to individual
screen instances and follow reinitialization. The model-loading adapters
run on each reload. A per-item fluid handler is independent of the global
provider. These three groups account for all 36 numbered method bindings.

The 11 operation-specific adapters are searchable by their Java names. The
[custom event macro](custom-events.md) selects among the six public
event factory overloads. [Creative tabs](../java/bridge/content/ContentItems.java.in)
target a tab by key and [game rules](../java/bridge/content/ContentRules.java.in)
call back for a declared rule. The [registry fixture](../tests/fixtures/lifecycle/src/registry_sync.rs)
uses entry-added and remap callbacks on selected registries. Raw registry
IDs are temporary. Test remapping with genuinely different remote assignments.
The [attachment fixture](../tests/fixtures/lifecycle/src/attachments.rs)
subscribes to `onAttachedSet` for a specific entity and attachment type.
It tests replacement, removal and watching another instance. Cover other
attachment targets and synchronization lifetimes separately.

## Inspect the current bindings

Run `cargo fabric coverage --events` to compare the generated registration
catalog in this CLI with the verified Fabric API bundle. Add `--json` to see
all public types in each module, including those without events. With the
bundle cached, `cargo fabric --offline coverage --events --json` needs no
game download, JDK or Gradle.

Under each type, `fields` maps a static event name to its generated numeric
identifier or `null` for a missing binding. Zero is a valid identifier.
`methods` distinguishes static and instance methods by full JVM signature.
The `generated_methods` map associates each catalog-backed method with a
numeric callback ID. The `adapter_methods` map gives the search key for
each specialized operation. Both maps omit empty entries. The CLI checks
the declaring module and type, the entire descriptor and the receiver.
Two routes cannot claim the same method.

For example, `cargo fabric --offline api EventFactory.createArrayBacked`
finds two overloads. Use `cargo fabric --offline api adapter.custom_event.direct`
to see how to select the one with an explicit empty invoker. Search for
`adapter.attachment_change` to find the listener tied to one attachment
and target. Test that another target does not receive that notification.

An event-returning method without a key in either map still needs investigation.
A key describes the Rust operation available. Check supported values, side
and lifetime separately. Class counts describe scope only.

### Check a method, field or constructor

Use `cargo fabric coverage --fabric` for the public declarations in each
module. Add `--json` for a searchable inventory. This scan shares the
static translation cache with packaging, so an offline run needs the
verified Fabric bundle, Minecraft client and Loader. Neither coverage
mode starts a JVM or runs mod code.

The distribution declares 1,100 public fields, 52 constructors and 2,116
methods, including 82 compiler-generated bridges. The 918 exact matches
comprise 200 event fields, 36 event methods, 662 typed tag constants,
17 view methods and three translated statics. The 21 view keys
include declarations reachable through multiple typed views, such as
`AbstractLevelRenderContext.levelState`.
Treat the remaining 2,350 declarations as a work list. A method count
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
several keys contributes once to the bound count. The optional `adapter`
field identifies one of the 11 specialized event routes. This field is
separate from `bindings` and contributes nothing to the direct total.
The optional `rust_operation` key links 43 lookup, protocol and decision
declarations to their typed Rust equivalents. The `callback_for` list
identifies 231 abstract Fabric methods implemented by registered Rust
listeners. One more listener interface, Minecraft's `ChatDecorator`,
belongs to the game distribution.

Run `cargo fabric --offline coverage --fabric --gaps --json` to list
1,983 declarations that still need investigation across 406 types.
These comprise 674 instance methods, 568 static methods, 460 abstract
methods, 163 static fields, 58 enum constants, 52 constructors and
eight instance fields. Compare each candidate with high-level Rust
operations before adding an adapter. Real mod tests establish whether
its receiver, arguments, return values and lifecycle are supported.

| Key prefix | Generated access |
| --- | --- |
| `event.` | Registration for an event field or factory method |
| `method.` | A selected method or field on a typed view |
| `tag.` | A typed convention constant from a public static final tag field |
| `static.` | A translated static function callable from Rust |

For tags, the report covers declared constants, including 16-color
collections and block–item pairs. Check the name with
`cargo fabric --offline api ConventionalBlockItemTags::SKULLS`.
This pair intentionally maps to `c:skulls` for blocks and `minecraft:skulls`
for items. A tag name has a stable Rust representation. The current
[membership](../crates/fabric/src/content/tags.rs) comes from a live
registry and can change with a data pack.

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

The catalog baseline is `48312e3` and Fabric API `0.170.1+26.4.1`. Changes after this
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
