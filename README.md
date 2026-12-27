# Rust Fabric

Build Minecraft Fabric mods in Rust 2024. Cargo Fabric generates a Java entrypoint from the initializer traits you implement, selects the bindings your code uses and packages the native libraries into one JAR.

**Development preview for Minecraft 26.4.1.** The `mc-26-4-1` feature uses official names. The [bindings](docs/testing.md) cover 200 static Fabric event fields and 36 methods with numbered registrations. Eleven more event factories have specialized Rust adapters. The selected game and Fabric views expose 669 members across 146 types. The [coverage guide](docs/fabric-coverage.md) lists missing APIs and the game tests for implemented features. APIs can change between commits.

## Try an example

| Example | What to try |
| --- | --- |
| [HelloWorld](examples/hello-world/src/lib.rs) | Open the survival inventory. Each opening prints the occupied slots once. |
| [WorldEdit](examples/worldedit/README.md) | Test selections, block edits and undo on a disposable world. This is a partial port with its own [GPL license](examples/worldedit/resources/LICENSE.txt) and [notices](examples/worldedit/resources/NOTICE.txt). |
| [Ray tracing](examples/raytrace/src/lib.rs) | Try hardware ray queries on a compatible Vulkan device. See the [rendering tests and limits](examples/raytrace/README.md). |

## Build HelloWorld

Install a current stable Rust toolchain through rustup, the normal host linker for Rust, and Git. Run the following commands from the repository root. The first build needs internet access. Start with a host-only debug build. The CLI provisions the matching JDK and compile-time libraries. Packaging requires no system JDK, Gradle or shell wrapper.

```sh
cargo fabric build --debug
cargo fabric test --jar target/fabric/hello-world-0.1.0-dev.jar
```

The workspace alias runs the CLI from source. `cargo run -- build --debug` works too. The `-dev.jar` targets the CPU of the build machine. To try it locally, copy **`target/fabric/hello-world-0.1.0-dev.jar`** into the profile's `mods/` directory alongside [Fabric API](https://modrinth.com/mod/fabric-api). Use [Fabric Loader](https://fabricmc.net/use/) 0.20.1 or newer, Fabric API 0.170.1+26.4.1 or newer for the same game, and Java 25 or newer. The game launcher supplies the game JVM. Launchers that restrict native access can use `--enable-native-access=ALL-UNNAMED`.

## Make a mod

Install the Cargo subcommand from this checkout and create a sibling project. The Rust library is a local path dependency in this development version. Keep the checkout in place, or point `--fabric-path` or `RUST_FABRIC_PATH` at its `crates/fabric` directory when creating the mod.

```sh
cargo install --locked --path crates/cargo-fabric
cd ..
cargo fabric new my-mod
cd my-mod
cargo fabric build --debug
cargo fabric test --jar target/fabric/my-mod-0.1.0-dev.jar
```

The starter implements `ClientModInitializer`. Run `cargo fabric run client` and look for `my-mod loaded` in the log.

Use `cargo fabric init` inside an existing crate. It preserves existing Rust source and adds the library target, Fabric dependency and selected Minecraft feature. Add a mod root yourself if the source already exists. New projects include local CPU optimization, a warnings policy and Git setup.

Both commands install a mod-author [Agent Skill](https://agentskills.io/specification) under `.agents/skills/cargo-fabric/`. Run `cargo fabric skill [path]` to install just the skill. Each command fills in missing files and preserves edits to `SKILL.md` and `agents/openai.yaml`. Use `cargo fabric skill --force` to replace both with the templates from the installed CLI. No Node.js installation is required.

For example, this client initializer asks the generated Java adapter to check the screen before collecting an inventory snapshot. The closure receives owned Rust data.

```rust
use fabric::client::event::ClientTickEvents;
use fabric::event::filter::{Player, Screen};
use fabric::minecraft::client::gui::InventoryScreen;
use fabric::prelude::*;

#[fabric::init(id = "my-mod", group = "org.example")]
pub struct MyMod;

impl ClientModInitializer for MyMod {
    fn on_initialize_client() {
        ClientTickEvents::END_CLIENT_TICK
            .require_player()
            .when(Screen::is::<InventoryScreen>())
            .on_enter()
            .snapshot(Player::inventory())
            .register(|inventory| {
                println!("Player inventory:");
                for (index, stack) in inventory.iter().enumerate() {
                    if !stack.is_empty() {
                        println!("Slot {index}: {} x{}", stack.name(), stack.count());
                    }
                }
                Ok(())
            });
    }
}
```

Implement any nonempty combination of the following traits. The compiler discovers them even when the implementations are in other modules.

| Trait | Method | Generated Fabric entrypoint |
| --- | --- | --- |
| `PreLaunchEntrypoint` | `on_pre_launch()` | `preLaunch` before normal initialization. Avoid game classes and event registration |
| `ModInitializer` | `on_initialize()` | `main` on both sides |
| `ClientModInitializer` | `on_initialize_client()` | `client` on the physical client |
| `DedicatedServerModInitializer` | `on_initialize_server()` | `server` on the dedicated server |

The attribute accepts optional `id`, `group`, `artifact`, `name`, `description`, `license` and `version` strings. Use `#[fabric::init]` for Cargo defaults. Add `contact`, `icon` or extra `depends` in `[package.metadata.fabric]`. The contents of a crate's `resources/` folder go into the JAR. The CLI owns the Java classes, native files and `fabric.mod.json`.

## Find a Fabric binding

Search the local catalog by Fabric module, Java declaration, Rust name or argument type. This works outside a Cargo project and with an empty Java cache.

```sh
cargo fabric --offline api UseItemCallback
cargo fabric api getItemInHand
cargo fabric --offline api ConventionalItemTags::ORES
cargo fabric api fabric-networking-api-v1
cargo fabric api --json
```

You can search convention tags by field or by a resource name such as `c:ores`. Constants identify a tag. To check whether an item belongs to it, use [typed membership](crates/fabric/src/content/tags.rs) with the live server or server level. A pack reload can change the result. Block and item keys can differ even when the two fields share a name.

Use `fabric::client::event` for physical client events and `fabric::event` for shared and server events. For example, install this callback from `ModInitializer::on_initialize` to observe item use on the logical server. Returning `Pass` lets Fabric continue handling the action.

```rust
use fabric::event::UseItemCallback;
use fabric::minecraft::InteractionResult;

fn observe_items() {
    UseItemCallback::EVENT.register(|player, level, hand| {
        if !level.is_client_side()? {
            let stack = player.item_in_hand(hand)?;
            if !stack.is_empty()? {
                println!("Using {} items in {hand:?}", stack.count()?);
            }
        }
        Ok(InteractionResult::Pass)
    });
}
```

The callback receives borrowed, typed views and a Rust `InteractionHand` enum. The generator maps Java nullability to `Option`, strings to `String` or `&str`, and lists and arrays to `Vec`. Use `?` to propagate binding errors. See the [event families, decisions and test coverage](docs/testing.md#supported-surface).

## Events and data

There is one Fabric listener per subscribed event per mod. The adapter makes one JNI dispatch for eligible listeners. [Generated tick filters](docs/event-builders.md) can skip that call entirely. Reading live Java objects from Rust can require additional calls. Java's Foreign Function and Memory API (Project Panama) handles the native initialization handshake. JNI carries the live event arguments. Primitive values cross directly and enums cross by ordinal.

**Custom events** let Java mods subscribe to a decision your Rust mod owns. Declare a synchronous function with `#[fabric::custom_event(class = "dev.example.AllowJump", behavior = "stop_on_false")]` and a signature such as `fn allow(height: i32) -> bool`. The generated interface exposes `AllowJump.EVENT.register(...)` and `AllowJump.fire(height)`. Calling the Rust function directly checks only your own rule. See [publishing events](docs/custom-events.md) for phases, exception handling and calling the Fabric invoker from Rust.

**Decision events** include boolean votes, `InteractionResult` and `Option<InteractionResult>`. Both `register` and `register_local` run synchronously in registration order. The event's Fabric policy determines when listeners can stop. The offline catalog prints that policy.

**Screen events** use the factories in `ScreenEvents`, `ScreenKeyboardEvents` and `ScreenMouseEvents`. Register during client initialization. Fabric recreates the events on each screen initialization or resize. A newly selected factory starts with the next such initialization. If the factory already has a listener, a new listener joins its next invocation. One shared `BEFORE_INIT` adapter sets up the selected callbacks on the client thread. It enters Rust for `BEFORE_INIT` only when your mod subscribes to that event.

For example, `ScreenKeyboardEvents::ALLOW_KEY_PRESS.register(|_, key| Ok(key.key()? != 65));` rejects the A key on every screen. Returning `false` from an `ALLOW_*` listener stops later listeners. Each `AFTER_MOUSE_*` listener receives the current `consumed` flag, including earlier votes. Return `true` to consume the input, or `false` to leave that flag unchanged. Every after-listener still runs in order.

**Per-item fluid providers** use `fabric::event::FluidStorage::COMBINED_ITEM_API_PROVIDER.register(item, listener)` during common initialization. Pass an `ItemKey` and a `Send + Sync` listener returning `Result<Option<ItemFluid>>`. The item must exist when initialization returns and accept a combined provider. Multiple listeners for the same key share one adapter. Fabric tries the matching item providers before `GENERAL_COMBINED_PROVIDER` and appends the general answers when a per-item offer succeeds. An unrelated item never enters the per-item callback. The adapter preserves duplicate offers and declines component-bearing variants.

**Model loading** uses `fabric::client::event::ModelLoadingPlugin`. Register during `on_initialize_client`. The seven modifiers run during resource loading or baking and require `Send + Sync` closures. Fabric calls one plugin per mod at the default modifier phase on each reload. Each closure receives an identifier and the previous Rust decision for that stage. Returning the previous decision preserves it. Returning `Input` restores the model the mod received at the start of that stage.

`MODIFY_MODEL_ON_LOAD` accepts `fabric::client::model::Occlusion::{Input, Enabled, Disabled}` and receives the model resource ID. For blocks and items, the load and before/after bake callbacks receive the block or item ID and accept `Geometry::{Input, Hidden}`. Hiding keeps the block particle material or the item properties. These effects operate on all states of a given block. Arbitrary model replacement, custom phases and access to live game objects are outside this API.

**Notification events** return `Ok(())`. Choose a registration method based on the work.

- **`register`** accepts an independent `FnMut` listener that can own ordinary Rust state. One listener runs inline. Multiple listeners run through a bounded Rayon pool and join before the event returns. The crate serializes concurrent access to each listener's state, including from the client and integrated server. Game reads go through the originating thread and share a per-event cache. Game writes use exclusive access and invalidate the cache.
- **`register_local`** runs in registration order before ordinary notification listeners. Use it for changes that must stay together on the event thread. Client tick handlers can keep `Rc` or `Cell` state on the client thread. Network callbacks can run on a different thread. Defer game changes to a tick and verify the current session first.
- **`parallel` and `parallel_collect`** let you take one owned snapshot and give it to multiple workers. The latter returns results to the game thread in registration order. Prefer this approach for CPU work that would otherwise query many Java objects.
- **`register_async`** takes an async function or a closure returning a `Send + 'static` future. Tokio runs it without blocking the tick. **`register_async_with`** captures owned input on the game thread first. By default, the listener skips new work while a future is pending. See [event builders](docs/event-builders.md) for capacity options and cancellation. Apply results in a later game-thread callback.

```rust
async fn refresh_cache() {
    // Await independent Rust I/O here.
}

fn install() -> std::io::Result<()> {
    use fabric::client::event::ClientTickEvents;
    ClientTickEvents::END_CLIENT_TICK.register_async(refresh_cache)?;
    Ok(())
}
```

The default features include `parallel` and `async`. Set `default-features = false` on the Fabric dependency and select `features = ["mc-26-4-1"]` for an inline-only build. Both worker runtimes initialize on demand. Keep side effects independent across ordinary callbacks. Individual game writes are serialized, and their order across workers is unspecified.

Call `client.items()?`, `client.blocks()?` or their server equivalents to initialize independent Rust lookup tables. Look up a namespaced key with `items.id("minecraft:diamond")`. Internal indices are scoped to a running mod. Persist namespaced keys. An inventory's `snapshot()?` transfers all slots in one bulk Java call. The returned values own their data and can outlive the callback. Slot presence is always retained. Other fields follow the Rust accessors you use. Calling `stack.item()` needs the item index, which initializes on the first matching snapshot. A whole-snapshot comparison or debug print observes every field. See [HelloWorld](examples/hello-world/src/lib.rs) and the [lifecycle fixture](tests/fixtures/lifecycle/src/lib.rs).

For a client renderer, [subscribe to loaded sections](docs/section-light.md) with `fabric::client::sections::Stream` for mapped blocks or `LitStream` for blocks with raw block and sky light. The [raytracing example](examples/raytrace/src/lib.rs) uses the block stream and receives Vulkan frames through Panama.

Use a [Fabric mod protocol](docs/mod-protocols.md) to advertise a capability, require a compatible version or inspect a connected peer. Check the live channel separately before sending a packet.

For server PLAY packets, register a static [`PlayChannel`](crates/fabric/src/server/play.rs) in `ModInitializer::on_initialize`. Limit incoming and outgoing payloads separately. Replies use the current player's connection token, which expires on reconnect. The [PLAY fixture](tests/fixtures/play/src/lib.rs) exercises replies, stale sessions and sharing a modpack with another codec owner.

## Optional Java launcher

A mod with a desktop helper can set these Cargo keys to support `java -jar`
alongside the Fabric entrypoints inferred from Rust.

```toml
[package.metadata.fabric]
java-sources = "bridge"
main-class = "dev.example.Launch"
mapping-namespace = "official"
```

The helper can also come from `java-classes`. Cargo Fabric requires a qualified
binary class name and checks that the class ships in the outer JAR. Java 25
resolves the launch method. Test the helper with `java -jar` in isolation
because Fabric and Minecraft are absent from the standalone classpath.
Both manifest keys are optional. Cargo Fabric accepts only `official`
for the 26.4.1 target. With both keys omitted the manifest contains only its version.

## Minecraft-provided Java libraries

If your Java adapters reference Minecraft libraries, select the groups they
need in the mod's Cargo manifest. For example, use Authlib to expose a
`com.mojang.authlib.GameProfile` field.

```toml
[package.metadata.fabric]
java-sources = "bridge"
java-provided = ["authlib"]
```

| Group | Libraries supplied by Minecraft 26.4.1 |
| --- | --- |
| `authlib` | Mojang Authlib 13.0.85 |
| `gson` | Gson 2.15.0 |
| `guava` | Guava 33.8.0-jre and failureaccess 1.0.3 |
| `log4j-api` | Log4j API 2.26.0 |

When an adapter extends `AbstractFuture`, add `"guava-annotations"` alongside
`"guava"`. This separate compile-only group supplies J2ObjC annotations
3.1 (Apache-2.0) so javac can read Guava's class metadata with warnings
treated as errors. Minecraft does not provide these annotations at runtime.

Omit `java-provided` if no group is needed. The base classpath already
includes JSpecify 1.0.1. Cargo Fabric checks SHA-256 on download and cache
reuse against [the version pins](versions/26.4.1-tools.json). It adds the
selected libraries to the compile classpath and leaves them out of your
JAR. A standalone Java launcher must supply its own runtime classpath.

Run `cargo test -p cargo-fabric checked_provided -- --ignored` to compile
an adapter, exercise cached offline packaging and check the JAR contents.

## Relocated Java libraries

To compile against Adventure components and keys, pick a private package
under the mod's namespace.

```toml
[package.metadata.fabric]
java-sources = "bridge"

[[package.metadata.fabric.java-relocated]]
library = "adventure-api-5.2.0"
packages = { "net.kyori.adventure" = "org.example.mod.adventure" }
```

Import `org.example.mod.adventure.text.Component` and
`org.example.mod.adventure.key.Key` in your Java sources. For example,
`Component.text("Hello")` creates a literal. This option packages the
[Adventure API and Key](https://github.com/PaperMC/adventure) classes
and MIT notice. It adds no serializer or platform implementation.
See [the migration guide](https://docs.papermc.io/adventure/migration/text-3.x/)
for API differences from legacy text adapters.

Cargo Fabric downloads the two [pinned inputs](crates/cargo-fabric/src/bridge/relocated.rs)
on first use. It checks their digests before every relocation, including
offline builds. Omit the table to skip the downloads and class processing.
Use a unique package for each mod and avoid supplying those classes through
other dependencies.

## What ships in the JAR

`cargo fabric build`, `package` and `native` select bindings automatically. The CLI first links a small discovery build with the requested features and target. A second build includes the reachable JNI methods, types, event adapters and data helpers. This follows references through macros, generic functions, trait objects and dependencies. A reachable runtime branch can keep a binding even when the branch never runs in a particular play session. Editors and ordinary `cargo check` retain the complete typed API.

Repeated builds automatically reuse compiled Java when the generated and supplied Java inputs stay the same. Keep the JAR and its `.bindings.json` side by side in `target/fabric`. For a Rust-only edit, the packager copies unchanged compressed entries into a new archive and replaces just the changed native libraries and their checksums. The JAR is published atomically. An identical build leaves it untouched. [Check Java reuse](docs/testing.md#checking-java-adapter-reuse) to see what invalidates the cache.

For the HelloWorld debug build, inspect `target/fabric/hello-world-0.1.0-dev.bindings.json` and the adjacent `.java` file. The report lists the direct calls, why dependencies were retained, the path to generated Rust, the dispatcher arguments, the platforms and the JAR digest. HelloWorld reads slot presence, count and display name. Its Java bridge skips both registries and the damage and stackability getters. A mod without listeners has no JNI event dispatcher or event adapter.

Use `--features a,b` and `--no-default-features` to control mod features. For reflection or externally selected callbacks, use `--full-api`, set `full-api = true` under `[package.metadata.fabric]`, or call `fabric::retain_all()` in reachable Rust. The CLI also rebuilds with all bindings if it finds an unresolved call after selection. All targets in one JAR must agree on the selected bindings. Use `--full-api` on each builder if target-specific code requires different binding sets. Lookup tables still initialize on first use.

## Commands

| Command | Purpose |
| --- | --- |
| `cargo fabric cache status` | Count managed downloads, toolchains, linker inputs and abandoned work |
| `cargo fabric cache verify` | Verify cached downloads and [selected managed JDK inputs](docs/testing.md#managed-jdk-verification) offline |
| `cargo fabric cache clean [--dry-run]` | Remove interrupted operations whose installer has exited |
| `cargo fabric api [query] [--json]` | Search supported types, members, helpers and callback signatures offline |
| `cargo fabric doctor` | Check the managed compiler, classpath and installed Rust targets |
| `cargo fabric build --debug` | Host-only debug JAR with local CPU settings |
| `cargo fabric build` or `cargo fabric package` | Portable release for Linux and Windows x86-64, Intel Mac and Apple Silicon |
| `cargo fabric package --native` | CPU-specific release for this host |
| `cargo fabric package --target linux-x86_64` | Optimized JAR with one portable Linux x86-64 library |
| `cargo fabric native --out native` | Export the host library with revision, lockfile and digest information. Use `--target` to select a platform explicitly |
| `cargo fabric package --from-dir native` | Assemble artifacts from matching native runners |
| `cargo fabric test` | Run Rust tests and load the host library in a clean JVM |
| `cargo fabric test --client` | Run the client GameTest with the host debug build. Pass `--jar <path>` for a [Linux release check](docs/testing.md#test-matrix). `--production` builds all four platforms |
| `cargo fabric run client` or `run server` | Launch an isolated game using the development JAR |
| `cargo fabric generate --check` | Validate the binding snapshot against source and bytecode |

For `build`, `native`, `run` and `test`, use `-p <package>` or `--manifest-path <path>` to select a mod. Game runs and binding generation provision a pinned Gradle distribution and use Fabric Loom. They need a network connection on first use. A client run needs a display and graphics support. A normal server launch leaves Minecraft's EULA decision to the operator.

Worktrees can share one cache. Cargo Fabric locks each download and tool installation separately and publishes it after verification. If a process exits during extraction, the next installer removes its unfinished work. A damaged legacy tool directory is preserved under `recovered-*` before repair.

The cache commands never fetch dependencies. Status reports logical file lengths. Verification checks cached downloads and, on Linux x86-64, [selected files in the installed managed JDK](docs/testing.md#managed-jdk-verification). Unused downloads are optional. Preview cleanup with `cargo fabric cache clean --dry-run`. Cleanup skips active installers, unrecognized files, completed entries and recovered copies. A completed version may still be in use by another project.

Set `RUST_FABRIC_HOME` to relocate the CLI cache or `RUST_FABRIC_JDK` to use an existing JDK 25. Repeat `cargo fabric --offline build --debug` after warming the Cargo and managed tool caches. A universal release also needs the Rust targets and cross-linker inputs for every platform. Game launches also depend on Gradle, Loom and game assets. The managed tooling does not change the system Java configuration.

For development, run `bash scripts/check.sh --install` once to install the local pre-commit hook. See [AGENTS.md](AGENTS.md), [tests and platform limits](docs/testing.md) and [binding selection checklist](TODO.md).
