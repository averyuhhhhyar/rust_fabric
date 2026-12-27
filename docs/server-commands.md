# Server commands on Minecraft 26.4.1

A mod can register commands from `ModInitializer` for both integrated and dedicated servers. Use `DedicatedServerModInitializer` if the mod only belongs on a dedicated server. Registration publishes the command tree when Fabric builds or reloads the dispatcher. Duplicate literals return a registration error.

```rust
use fabric::{
    ModInitializer, Result,
    server::commands::{self, Command, Context},
};

#[fabric::init(id = "coordinate-check")]
pub struct Coordinates;

impl ModInitializer for Coordinates {
    fn on_initialize() {
        let command = Command::new("whereami", position).permission("example:whereami");
        if let Err(error) = commands::register(command) {
            eprintln!("{error}");
        }
    }
}

fn position(context: &mut Context<'_, '_>, _literal: &str, _args: &str) -> Result<i32> {
    let p = context.position()?;
    context.reply(&format!("{}, {}, {}", p.x, p.y, p.z), 0x55ff55)?;
    Ok(1)
}
```

Minecraft removes one leading slash. The example registers `/whereami`. A literal named `/whereami` would accept `//whereami`. The callback receives the registered literal and the argument tail with its original spacing. Register a completion function with `.suggestions(handler)` to offer server-side replacements for the last word or comma-separated list element.

The default policy requires game-master permission. A Fabric permission node also falls back to game-master access when no provider decides. Call `.public()` to explicitly allow everyone. The adapter rechecks the requirement at execution and suggestion time.

For multi-colored output, pass literal `Span` values to `context.reply_styled`. The bridge sends one chat message, counts Unicode UTF-16 offsets for Java, and never parses the text as JSON or a command. Use `context.teleport_player(x, y, z)` to move the executing player in the current dimension while preserving orientation. It returns false for console sources or coordinates outside Minecraft's supported range. Choose a safe destination before teleporting.

### Permissions, aliases and completions

Call `aliases(&["othername"])` to register additional literals atomically. A collision rejects the entire registration. Each callback sees the literal the player actually invoked. `context.redirected()` reports whether execution started inside another command, such as `/execute run`. It treats a skipped leading slash in a `StringReader` as a direct invocation. A dispatcher that starts at another nonzero cursor position counts as a redirect. The argument tail still starts after the invoked literal.

Use `.requires(Permission::level::<2>())` for game-master permission or `.requires(Permission::AnyOf(&["example:edit", "example:admin"]))` for alternatives. `Permission::AllOf` requires every node. Groups must be nonempty. Each node uses the same Fabric fallback as `.permission(...)`.

For a custom replacement range, use `.complete(handler)` in place of `.suggestions(handler)`. Return `Suggestions::replace(start, choices)` with a byte offset relative to the supplied Rust argument tail. The framework checks UTF-8 boundaries and converts to Java UTF-16 offsets. `Suggestions::word(raw, choices)` also understands balanced groups and a quoted word containing spaces.

```rust
use fabric::server::brigadier::Suggestions;
let raw = "😀 β \"two wo";
let choices = Suggestions::word(raw, vec!["\"two words.schem\"".into()]);
assert_eq!(&raw[choices.start()..], "\"two wo");
```

## Parsing a custom argument tail

Use `fabric::server::brigadier::Input::new(raw)` on the original tail passed to a command handler. `read()` borrows a word and retains its UTF-8 byte range. Whitespace inside quotes and balanced parentheses, square brackets and braces stays within the word. Groups can nest up to 64 levels. Use `token.raw()` for block expressions and `token.value()` to decode a quoted file name. `parse::<T>()` uses Rust's `FromStr` and `optional::<T>()` leaves the cursor unchanged when the next word has a different type.

```rust
let mut input = Input::new(r#"-agm "stone, dirt" -12.5 -- -h"#);
let args = input.flags("ag", "m")?;
assert!(args.has('a') && args.has('g'));
assert_eq!(args.value('m').unwrap().value(), "stone, dirt");
assert_eq!(args.positionals()[0].parse::<f64>()?, -12.5);
assert_eq!(args.positionals()[1].raw(), "-h");
```

The last letter in a group may consume the next word. Repeated flags keep their order. Use `flags_permissive` to preserve a whole group containing an unknown flag as a positional token. This lets a mod supply its own mask or pattern parser. Minecraft still handles routing, permissions, the client command tree and redirects.

## Actor feedback

Use `context.reply` for plain messages or `reply_styled` for color runs. The optional `reply_rich` helper adds formatting, hover text, clipboard actions and command links. It sends all spans in one message. Only use trusted commands for clickable links.

Use `RichSpan::translatable("biome.minecraft.desert")` for a translation key without format arguments. Minecraft resolves the name using the receiving client’s language and resource packs. Use `RichSpan::new(text)` for a literal string such as a command or player name.

```rust
use fabric::server::chat::{Click, RichSpan};

context.reply_rich(&[
    RichSpan::new("Position ").bold(),
    RichSpan::new("10,85,42")
        .color(0x55ffff)
        .hover("Copy coordinates", None)
        .click(Click::Copy("10,85,42")),
])?;
```

Read `context.player_name()` or `context.held_item(Hand::Main)` for the executing player, and `context.online_player_id(name)` to resolve another online player. A non-player source has no name or held item. `context.give_item("minecraft:compass", 1)` offers one default stack through vanilla inventory insertion. It returns the number consumed, which can include discarded excess in creative mode. `context.config_dir()` resolves Fabric Loader's actual configuration directory even if the launcher changed its working directory. Each of these methods is selected independently.

## Player context from a server event

Use `commands::with_player(player, |source| { ... })` in a synchronous player callback to borrow the same server-thread world and message helpers. It returns `Ok(None)` for client-side players or calls outside the actor's server thread. The helper borrows the callback frame exclusively. Read other live arguments before entering the closure. Use `commands::with_server_player` when an event or player-list lookup provides a `ServerPlayer` directly. Workers cannot construct an actor context. Event-only mods omit the command dispatcher and Fabric command registration. The permission helper is selected when an event checks access or when the mod registers commands. Check permissions explicitly before editing a world or inventory. `items` shares the lazy Minecraft item table used by server event views. `held_item` resolves a registry key, `held_name` returns the stack name without anvil overrides and `item_name` resolves default item text in the server locale.

### Borrowing the original command in Java

Call `context.with_command_java(begin, run, finish)` directly in your execution handler, before changing levels or update options. This opts the mod into `server.command_java`. For a single source or level lookup, `with_source_java` and `with_level_java` work independently.

1. `begin` receives `&mut Java`, a borrowed `CommandSourceStack` object and a borrowed `JString` with the original Brigadier input. This preserves a skipped slash and the outer command on redirects. Return a local `JObject` as an observation token, or null to skip `finish`.
2. `run` receives the command context and a Boolean indicating whether the token is present. Recheck permissions before editing if an observer may have changed access. A token grants no permissions.
3. After a successful `run` with a token, `finish` receives `&mut Java`, the token and a shared reference to the result. It cannot roll back a completed edit.

All stages run on the owning server thread. Each nested invocation gets a separate local frame. Avoid unbounded recursion if a listener can issue commands. Propagate JNI errors immediately. An error or panic skips further stages and releases local references. Never rely on `finish` for resource cleanup.

## Reading and writing blocks

Use `context.block_state("oak_log[axis=x]")` to resolve a state and `context.block_name(id)` to recover its canonical form. Raw state IDs belong to the active Minecraft registry.

`context.blocks()` shares the lazy key registry with server and client events. Its `BlockId` identifies a block type, while a `StateId` additionally identifies its property values. Use `context.state_traits(id)` for intrinsic air, legacy solidity, liquid and block-entity flags. Legacy solidity is unsuitable for collision tests, which can depend on neighboring blocks and the player.

`context.snapshot(Volume { min, max })` reads inclusive bounds. X changes fastest, followed by Z and then Y. An invalid world position returns -1. `Edits` stores ordered positions and state IDs and supports repeated writes to the same coordinate. `context.apply(&edits)` uses Minecraft's ordinary update path and reports the previous state ID per successful write. An unchanged, invalid or rejected position returns -1. These methods transfer state IDs only. They do not capture block-entity data. A Minecraft exception can interrupt an edit after earlier writes have taken effect.

Each call supports up to `MAX_BATCH` positions. For larger jobs, divide the region into tiles. Keep the live context on its originating server thread. Workers can process owned arrays and build edits, then return those edits for application on the server thread. With the standard Fabric API dependency, `cargo fabric build` resolves the pinned command and permission modules for compilation. The JAR's bindings report lists the generated command source when it is used.

### Reusing native state buffers

Use `snapshot_into` and `apply_into` to reuse a Rust buffer between tiles. Each slice must have exactly one element per position or edit. Both calls preserve the order and return values of the array API.

```rust
let mut states = vec![0; region.size().expect("validated region")];
context.snapshot_into(region, &mut states)?;
// Build edits on the server or from an owned snapshot on a worker.
let mut previous = vec![0; edits.len()];
context.apply_into(&edits, &mut previous)?;
```

Each operation makes one synchronous JNI call. A generated Java adapter borrows the Rust memory through a confined Panama arena. It reads edits through a read-only segment and fills the result using native-endian 32-bit integers. The arena closes before Rust regains access, including on exceptions. An exception can leave a partially written result, so discard the output on error. The packager omits the native transfer adapter for mods using only ordinary arrays. Measure the workload before choosing between the two paths.

The two snapshot methods share a read-only section reader for ordinary loaded chunks. It uses section-local half-open coordinates, writes X first, then Z and Y, and expands a uniform palette using one raw state ID. An all-air section returns normal air, matching `LevelChunk.getBlockState`. A mixed section retains each raw state, including cave and void air. Missing chunks, custom level or chunk subclasses and out-of-world boxes use the original position-by-position read. Partial results from probing loaded chunks are overwritten before return. The fast path never loads a missing chunk. Edits still call the normal game mutation APIs.

### Preserving block entities

For a clipboard or undo log, call `context.snapshot_with_entities(volume)`. Its `BlockBatch` contains the same X/Z/Y-ordered IDs and a sparse `BlockEntities` table. Each table entry pairs a row index with a shared, uncompressed big-endian NBT compound. The compound includes the Minecraft entity type ID and components. Coordinates come from the destination row so a copied chest retains its inventory at a new location.

`context.apply_with_entities(&edits, &entities)` returns the prior IDs and tags of changed positions. It suppresses replacement drops to avoid duplicating inventories. All supplied payloads are decoded and matched to target block states before the first write. Invalid rows and duplicate indices are errors. Each encoded table is limited to `MAX_ENTITY_BYTES` (32 MiB including eight framing bytes per payload).

Check `batch.next_row` after each write. The adapter sizes each old tag immediately before the associated write, including when several edits target one block. If the next tag would exceed the return budget, the adapter leaves that row untouched and returns the completed prefix with its undo data. Save the prefix, then resume with `context.apply_entity_window(&edits, &entities, next_row, MAX_ENTITY_BYTES)`. The returned IDs and tags start at local index zero. The next row is an absolute input index. If it equals the requested starting row, a single tag exceeded the budget and no progress was possible. A complete batch has no next row. Snapshots have no writes and fail if the entire result exceeds the limit. Unexpected server exceptions during mutation can still interrupt a batch.

Plain blocks cause no extra NBT transfer. The packager includes the NBT adapter only for mods using the extended methods. The existing state-only methods remain available for callers that intentionally omit entity data.

## Verification

`cargo test -p cargo-fabric checked_sections -- --ignored --nocapture` compiles the clipped, streaming and combined readers with the managed JDK and selected game JARs. It runs the compiled helper against deterministic stand-ins, checking every output word, padding, invalid ranges, arena closure, nested reads and palette notifications. Run the server tests below to cover real world access.

`cargo fabric test -p commands-fixture --server -F transfers` also exercises both transfer paths on the same section, including repeated edits, invalid positions, unmodified guard words and mismatched lengths. The fixture also compares every cell of two 19 × 17 × 23 boxes to `ServerLevel.getBlockState`, one crossing loaded section boundaries and one starting below the world.

`cargo fabric test -p commands-fixture --server` dispatches the same command on a real Fabric server with and without permission. It checks a Unicode argument tail, nested redirects with empty and space-prefixed arguments, block-state resolution, writes, snapshots and unchanged-block results. Even direct invocation of a parsed node rejects an unauthorized actor or an off-thread caller. Build the fixture with `--no-default-features` to check that command-only code omits all block helpers. The selection tests also cover the dependency from block edits to the command adapter.

### Sparse coordinates

Use `snapshot_points_into(&[[x, y, z], ...], &mut states)` for a trace or sparse selection whose bounding cuboid contains many unrelated blocks. Supply initialized buffers of equal length up to `MAX_BATCH`. Every input row produces one raw state ID, including repeats, with -1 for an out-of-bounds point. A single synchronous call borrows unpadded XYZ words and mutable result words through the same confined native transfer used for volume snapshots. Limit a trace to a chunk at a time so passing a distant target cannot load chunks beyond an early obstruction.

The optional game_time helper returns the dimension's current game time. Use it to coalesce related interactions and reset state on disconnect or dimension change. The set_flying helper changes the player's active flight state if allowed by Minecraft. It cannot grant permission to fly.

### Target another loaded level

`Context::levels` returns owned `LevelInfo` values with the dimension key, dimension type, and save name. The dimension key identifies a level even if two loaded levels share a dimension type. Use `with_level` to borrow a new context with that key and the same absolute position. The server resolves it each time. Missing or unloaded dimensions produce `None`. The original level, position, inventory, permissions, and reply destination are unchanged.

```rust
let count = source.with_level("minecraft:the_nether", |nether| {
    let data = nether.snapshot(region)?;
    Ok(data.len())
})?;
```

Recheck dimension-specific permissions before a cross-level mutation. Only owned data can leave the server callback.

### Query block properties

`source.block_properties("minecraft:oak_log")?` returns an owned list of names and legal state values. For an oak log the list contains `axis` with `x`, `y` and `z`. An unknown identifier returns `None` and a block such as stone returns an empty list. One server call reads all the properties for the requested block. The block key table remains lazy.

### Read and update biomes

`source.biomes()?` enumerates loaded registry keys. `source.snapshot_biomes(volume)?` returns the resolved biome at each block in X, Z, Y order on 26.4.1. The batch owns a key palette and one native-endian i32 slot per block. -1 marks missing cells. Compare keys when crossing batches. Never persist a slot number.

```rust
use fabric::server::biomes::{Biome, BiomeEdits};
let desert = Biome::from_key("minecraft:desert").unwrap();
let mut edits = BiomeEdits::default();
edits.push(position, &desert)?;
if let Some(previous) = source.apply_biomes(&edits)? {
    assert_eq!(previous.len(), 1);
}
```

Use `BiomeEdits` for up to `MAX_BATCH` ordered writes per call. Each row contains X, Y, Z and a batch-local i32 key index. The game thread resolves all keys before the first write. A missing data pack key returns `None` without changing the world. The result uses input order and includes the previous biome for each successful write, including repeated positions. Out-of-bounds positions return no biome. A Java exception may leave partial changes.

The adapter updates resolved biome palettes, marks changed chunks dirty and notifies watching clients. It leaves world generation and blocks alone. The scoped addresses are valid only until the call returns. Worker tasks can own batches or prepare edits, but must return them to the server thread for application.

### Call a generated Java method

Use `with_java` for a typed Java operation that must run on the command thread. The same bridge is available in `with_level` and player contexts. A failed method call may leave a pending exception, so propagate the error immediately. The current command context is exclusively borrowed, and a local object cannot leave the callback. Return owned strings or numbers before scheduling worker tasks.

```rust
use fabric::{Result, java::Java, server::commands::Context};

#[fabric::java_method(class = "java.lang.Integer", name = "parseInt")]
fn parse_int(java: &mut Java, value: &str) -> Result<i32> {}

fn parse_like_java(source: &mut Context, input: &str) -> Result<i32> {
    source.with_java(|java| parse_int(java, input))
}
```

This example illustrates Java conversion rules. Prefer ordinary Rust parsing where equivalent. For multiple records, transfer a batch in one adapter call instead of invoking the method for every block.
