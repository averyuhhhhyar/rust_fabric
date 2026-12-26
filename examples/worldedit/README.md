# WorldEdit for Rust Fabric

This is an independent, work-in-progress Fabric example for Minecraft 26.4.1. It translates [EngineHub WorldEdit 7.4.7-beta-01](https://github.com/EngineHub/WorldEdit/tree/1139169747ba8c7ff164a0e1d4dd6556788eef63) into Rust. The reference is the upstream Java source at commit `1139169747ba8c7ff164a0e1d4dd6556788eef63`. The example is licensed under [GPL-3.0-or-later](resources/LICENSE.txt). See [NOTICE.txt](resources/NOTICE.txt) for attribution and changes. Those terms apply to this example independently of the surrounding framework.

## Build and test

Run from the repository root.

```sh
cargo test -p worldedit
cargo fabric build -p worldedit --debug
cargo fabric test -p worldedit --server
cargo fabric build -p worldedit
```

The debug JAR targets the current host. The default release build packages the four supported native targets. Use one generated JAR from `target/fabric` with Fabric Loader and the matching Fabric API. The mod ID is `worldedit`. Run it separately from upstream WorldEdit, on an isolated test world backed up before editing.

Try `//pos1`, move a few blocks, then run `//pos2`, `//size`, `//set stone`, `//replace stone oak_log[axis=x]` and `//undo 2`. Use `//copy`, `//rotate 90`, move and `//paste` to copy the selection. The server GameTest checks non-operator denial, redo, sphere geometry, flood fill and chest contents before and after undo, copy, cut, rotation and paste.

## How the port works

- [The command catalog](src/command/catalog.rs) lists the current Brigadier literals, aliases, permission nodes, usage declarations and Rust handlers. As in WorldEdit, a literal with a leading slash becomes a double-slash command in game.
- [LocalSession](src/local_session.rs) owns per-player, per-dimension state on the server thread. Nested commands cannot mutably borrow an active session. A server shutdown clears all sessions.
- [EditSession](src/edit_session.rs) batches ordered writes through the framework. [History](src/history.rs) stores block states and sparse block-entity NBT. When the transfer buffer fills, the completed prefix is recorded before resuming. Minecraft can still interrupt an edit after a partial write.
- [ClipboardCommands](src/command/clipboard.rs) takes an owned snapshot before cut, move and other overlapping operations. A [clipboard](src/extent/clipboard.rs) keeps transformations separate from source blocks until paste. Block orientation is resolved once per unique state.
- [GenerationCommands](src/command/generation.rs) and [UtilityCommands](src/command/utility.rs) preserve the reference's write counting and traversal order. For example, `//sphere gold_block 3` reports 312 placements but occupies 179 distinct blocks. `//fill` visits its origin even when the starting block is solid.
- [The Fabric permission adapter](bridge/com/sk89q/worldedit/fabric/internal/FabricPermissionsProvider.java) exposes the Java signature used by the upstream permissions test. The [Rust implementation](src/platform/permissions.rs) normalizes node names and escapes UTF-8 bytes. No upstream runtime JAR is required.

## Current limits

Only the entries in the command catalog are wired. This version covers cuboid selections, masks and patterns, region changes, line drawing, shape generation, flood fills, undo, redo and block clipboards. Advanced selectors, schematics, tools, mobile entities, biomes, some block-specific rotations and the complete JVM API still need work. Each selection read is bounded to 16,777,216 cells and 32 MiB of encoded block-entity data. History is held in memory per actor and dimension. It keeps up to fifteen edits, evicting older entries above an estimated 96 MiB while retaining the latest edit even if larger. Do not use it on a production world.
