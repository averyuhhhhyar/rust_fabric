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

## Reading and writing blocks

Use `context.block_state("oak_log[axis=x]")` to resolve a state and `context.block_name(id)` to recover its canonical form. Raw state IDs belong to the active Minecraft registry.

`context.blocks()` shares the lazy key registry with server and client events. Its `BlockId` identifies a block type, while a `StateId` additionally identifies its property values. Use `context.state_traits(id)` for intrinsic air, legacy solidity, liquid and block-entity flags. Legacy solidity is unsuitable for collision tests, which can depend on neighboring blocks and the player.

`context.snapshot(Volume { min, max })` reads inclusive bounds. X changes fastest, followed by Z and then Y. An invalid world position returns -1. `Edits` stores ordered positions and state IDs and supports repeated writes to the same coordinate. `context.apply(&edits)` uses Minecraft's ordinary update path and reports the previous state ID per successful write. An unchanged, invalid or rejected position returns -1. These methods transfer state IDs only. They do not capture block-entity data. A Minecraft exception can interrupt an edit after earlier writes have taken effect.

Each call supports up to `MAX_BATCH` positions. For larger jobs, divide the region into tiles. Keep the live context on its originating server thread. Workers can process owned arrays and build edits, then return those edits for application on the server thread. With the standard Fabric API dependency, `cargo fabric build` resolves the pinned command and permission modules for compilation. The JAR's bindings report lists the generated command source when it is used.

## Verification

`cargo fabric test -p commands-fixture --server` dispatches the same command on a real Fabric server with and without permission. It checks a Unicode argument tail, nested redirects with empty and space-prefixed arguments, block-state resolution, writes, snapshots and unchanged-block results. Even direct invocation of a parsed node rejects an unauthorized actor or an off-thread caller. Build the fixture with `--no-default-features` to check that command-only code omits all block helpers. The selection tests also cover the dependency from block edits to the command adapter.
