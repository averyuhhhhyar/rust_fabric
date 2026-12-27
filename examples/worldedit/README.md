# WorldEdit for Rust Fabric

This is an independent, work-in-progress Fabric example for Minecraft 26.4.1. It translates [EngineHub WorldEdit 7.4.7-beta-01](https://github.com/EngineHub/WorldEdit/tree/1139169747ba8c7ff164a0e1d4dd6556788eef63) into Rust. The reference is the upstream Java source at commit `1139169747ba8c7ff164a0e1d4dd6556788eef63`. The example is licensed under [GPL-3.0-or-later](resources/LICENSE.txt). See [NOTICE.txt](resources/NOTICE.txt) for attribution and changes. Those terms apply to this example independently of the surrounding framework.

The version command identifies this port as `Fabric-Rust` and displays the upstream compatibility target separately. The build number comes from Cargo. This intentional difference also applies to the platform identifier in hover text. Capability rows list the providers available in this build.

If a command asks you to report an error, hover over the exception message to see the Rust source filename, line and column. Include that location and the build number with your report. Stock WorldEdit shows a Java stack trace here.

## Build and test

On Linux x86-64, run these commands from the repository root.

```sh
cargo test -p worldedit
cargo fabric build -p worldedit --debug
cargo fabric test -p worldedit --server
cargo fabric build -p worldedit --target linux-x86_64
```

The debug JAR targets the current host. The final command builds a Linux x86-64 release. Omit `--target` to package all four supported native targets. Use one generated JAR from `target/fabric` with Fabric Loader and the matching Fabric API. The mod ID is `worldedit`. Run it separately from upstream WorldEdit, on an isolated test world backed up before editing.

Try `//pos1`, move a few blocks, then run `//pos2`, `//size`, `//set stone`, `//replace stone oak_log[axis=x]` and `//undo 2`. Use `//copy`, `//rotate 90`, move and `//paste` to copy the selection. The server GameTest checks non-operator denial, redo, sphere geometry, flood fill and chest contents before and after undo, copy, cut, rotation and paste.

## How the port works

- [The command catalog](src/command/catalog.rs) lists the current Brigadier literals, aliases, permission nodes, usage declarations and Rust handlers. As in WorldEdit, a literal with a leading slash becomes a double-slash command in game.
- The internal [CommandEvent adapter](src/command/observe.rs) observes the original Brigadier input after the dispatcher checks permissions. Early listeners run before the Rust handler. Normal and late listeners see the same event after it returns. Cancellation signals that a command was handled. It cannot grant permission or veto an edit. The Rust handler checks access again after observers can change it and ignores redirected edits. Changes to subscriptions take effect on the next dispatch, including a nested dispatch.
- [LocalSession](src/local_session.rs) keeps tool bindings, the clipboard, the last script name and edit history with the actor across worlds. Each edit records its original level. Nested commands cannot mutably borrow an active session. A server shutdown clears all sessions.
- [EditSession](src/edit_session.rs) batches ordered writes through the framework. [History](src/history.rs) stores block states and sparse block-entity NBT. When the transfer buffer fills, the completed prefix is recorded before resuming. Minecraft can still interrupt an edit after a partial write.
- [ClipboardCommands](src/command/clipboard.rs) takes an owned snapshot before cut, move and other overlapping operations. A [clipboard](src/extent/clipboard.rs) keeps transformations separate from source blocks until paste. Block orientation is resolved once per unique state.
- [SchematicCommands](src/command/schematic.rs) saves Sponge v2 and v3 schematics and reads v1–v3 block data and v2–v3 biome palettes. Try `//copy`, `//schem save house`, `/clearclipboard`, `//schem load house.schem` and `//paste -o`. Use `-f` to replace a file. The default v3 format preserves biomes in three dimensions. Use `//schem save house sponge.2` for v2, which stores only the lowest biome in each column. The working directory is the game process's `config/worldedit/schematics`. The reader checks NBT size and nesting, the palette, every cell index and every block-entity coordinate before replacing a clipboard.
- [GenerationCommands](src/command/generation.rs) and [UtilityCommands](src/command/utility.rs) preserve the reference's write counting and traversal order. For example, `//sphere gold_block 3` reports 312 placements but occupies 179 distinct blocks. `//fill` visits its origin even when the starting block is solid.
- [The Fabric permission adapter](bridge/com/sk89q/worldedit/fabric/internal/FabricPermissionsProvider.java) exposes the Java signature used by the upstream permissions test. The [Rust implementation](src/platform/permissions.rs) normalizes node names and escapes UTF-8 bytes. No upstream runtime JAR is required.

Compare the packaged mod with the [server scenarios](../../tests/worldedit-server/README.md) and the [upstream test replay](../../tests/worldedit-server/upstream/README.md). The replay table counts upstream cases. Check the results for the specific JAR to see which passed.

The Java command adapters cover argument splitting and quoting through `CommandArgParser` and range adjustment through `CommandUtil.fixSuggestions`. Other WorldEdit command registration and formatting APIs remain incomplete.

## Calculations

Run `//calc (2+3)^2` or use `//calculate`, `//eval`, `//evaluate` or `//solve`. The server parses a [WorldEdit expression](src/internal/expression/mod.rs) into a Rust program. Player calculations run on the bounded CPU pool. A server can hold 32 pending calculations including replies awaiting delivery. Only ready replies activate the server tick handler. It verifies the original connection, UUID, level and permission on the game thread. Console calculations run synchronously because there is no player to look up later.

The evaluator covers numeric operators, variables, conditionals, bounded loops, common math functions and an environment interface for block queries. The calculator runs without a live world. Extended memory functions, noise, nearest-point helpers, exact formatting of some large numbers and some syntax diagnostics still need comparison with upstream.

## Registry data

The bundled platform loads WorldEdit's `blocks.json` and `items.json` through its configuration resource loader. A platform can supply its own copies. Each file and its decoded records must fit within 8 MiB. Missing or malformed input produces a warning and the platform falls back to translation keys and default materials. The [notice](resources/NOTICE.txt) records the exact upstream files and hashes.

The platform selects one `legacy.json` resource for historical numeric block and item IDs. An override replaces the default file entirely. Supply JSON objects named `blocks` and `items` with string keys such as `"1:0"` and string registry names. Blocks can include state properties. The loader tries the platform data fixer before parsing block states and only after direct lookup fails for an item. The platform can provide at most 65,536 entries per table and each block literal can contain at most 65,536 UTF-16 units. The same 8 MiB resource and output limits apply. The registered JVM objects are cached after first use.

## Current limits

Only the entries in the command catalog are wired. This version covers cuboid, round, polygonal and convex selections, masks and patterns, region changes, line drawing, shape generation, flood fills, undo, redo, block clipboards and local Sponge schematics. Use `//setbiome desert`, `//replacebiome $desert badlands` and `/biomeinfo` to edit and inspect biomes. Minecraft shares each biome sample across a 4×4×4 block cell, so a change can affect neighbors outside the selection. Advanced selectors, tools, mobile entities, some block-specific rotations and the complete JVM API still need work. Each selection read is bounded to 16,777,216 cells and 32 MiB of encoded block-entity data per batch. History is held in memory per actor. It keeps up to fifteen edits by default. Set `history-size` in `worldedit.properties` to raise the count. The minimum is fifteen and a reload applies on the next nonempty edit. The native history also limits the entry count and estimated payload size separately to 96 MiB each, retaining the latest edit even if larger. Do not use it on a production world.

Use `//copy -e` and `//paste -e` to include eligible in-game entities. A paste creates new identities. Undo can remove pasted entities, and redo can create replacements. Players and individual dragon parts are excluded. The transfer is limited to 1,024 entities and 4 MiB.

With `-e`, copy, stack and revolve include the non-player passengers of each selected vehicle, even when a passenger lies outside the selection. The group counts as one WorldEdit entity. Undo removes its surviving members by UUID and runtime ID, passengers first. If a pasted entity gains a new rider, dismount the rider before retrying undo.

To avoid losing source entities, cut and move still reject vehicles carrying passengers before changing blocks or replacing the clipboard. All operations reject mounted groups that contain a player or exceed the safety limits. Dismount passengers or omit `-e`.

The typed `CoreMcWorld.createEntity` API also verifies that every passenger loaded, remained attached and is visible by both runtime ID and UUID in the destination level. Upstream can report a successful copy after a failed insertion. Here a rejected group returns `null`, and an exception from an insertion callback propagates. Both cases leave the source in place when using `ExtentEntityCopy.setRemoving(true)`. Cleanup skips objects that moved to another level or acquired unrelated riders.

Loading, rotating or saving a schematic never spawns its entities. Use `//paste -e` or `/brush clipboard -e` for eligible imported groups. Omit `-e` for blocks only, or use `//paste -en` to select the destination without editing. Only use files from a source you trust. Each paste checks the actual destination registry and the coordinates of the transformed groups. Brushes keep the clipboard that was active at equip time.

The import path accepts registered vanilla passive creatures, armor stands, dropped items, frames, paintings, markers, plain minecarts and ordinary boats. It also handles block, item and text displays, interaction entities without saved player references and [selected monsters](src/extent/entities/imports/types.rs) including zombies, skeletons and spiders. Mobs use their normal Minecraft behavior when pasted. Display and interaction dimensions, view range and shadow radius must be in the range 0–256. The import path rejects unsupported groups before the block edit, including bosses, explosive and projectile entities, players, custom types, command or nested entity payloads, and some item components. The 1,024-member and 4 MiB limits include all passengers. Passenger nesting stops at 32 levels and the validator examines at most 65,536 data fields. Runtime identities are removed from a private copy. Other mods can still reject a spawn during the edit. Check the result before continuing or using undo.

Imported villagers can keep up to eight inventory stacks and 128 trade offers. The server checks their profession, variant and all item IDs before changing blocks. Saved gossip, memories other than activity timestamps, sleeping positions and iron golem anger targets can refer to the source world. Imports with those references fail before editing. To paste the blocks alone, omit `-e`.

Chest boats, chest rafts and chest minecarts can carry ordinary saved items. Imported vehicles must have distinct slots from 0 to 26 and cannot reference a loot table. The server checks each item against its active registry before placing blocks. Minecraft handles vehicle removal during undo. With entity drops enabled, undo can leave items on the ground and redo can restore the loaded vehicle. Check the area before repeating an edit.

To store schematics in a different folder, set `schematic-save-dir=builds/shared` in `config/worldedit/worldedit.properties`, then run `/we reload`. The schematic commands will use `config/worldedit/builds/shared` for saves, loads, listings and completions. The default is `schematics`. Existing files stay in their original folder. Use a relative directory inside `config/worldedit` without parent references or symbolic links. An invalid setting stops the operation without falling back to the default folder.

Java consumers can use `WorldEdit.getSchematicsManager()` to list safe local names, including files with ordinary extensions other than `.schem` or `.schematic`. The command store still enforces supported formats. The Java index refreshes on demand after ten seconds or on `update()`. A scan visits at most 4,096 entries, descends 32 levels and returns up to 1 MiB of names. If a scan fails or exceeds a limit, it returns an empty set. A configuration reload discards the previous index.

Schematic I/O runs synchronously. The MCEdit Alpha reader uses the active legacy registry for numeric block IDs. It accepts 12-bit IDs, tries metadata zero for unknown values and converts legacy tile data for signs, flower pots, note blocks, skulls, banners and beds. Remaining tile tags, including inventories, pass through Minecraft's data fixer from version 1.13.2. MCEdit entities remain inert during conversion and saving. The reader checks their positions, upgrades the original legacy compounds, then checks the resulting entity IDs and positions again. It rejects malformed records, unresolved block IDs, duplicate tile coordinates and incompatible plant variants before replacing the clipboard. Use strict JSON for structured sign text. MCEdit writing and online sharing are unavailable. Retain the originals when converting a schematic. The format names follow the reference command vocabulary. Local files use a confined directory, regular file checks and a staged write with no overwrite by default. The default config path assumes the process starts in its game directory. Schematic imports are limited to 128 MiB of decompressed NBT, 64 levels of nesting, 65,536 block states and 32 MiB of block-entity tags.

The [snapshot reader](src/world/snapshot/experimental/fs/mod.rs) reads directories and ZIP archives within a configured root. It accepts one nested world ZIP up to 256 MiB and up to 64 MiB of decompressed NBT per chunk. The outer archive stays on disk. Reading several chunks from a compressed region file may inflate the same prefix repeatedly.

The JVM `CoreMcDataFixer` upgrades compound tags from before data version 1343 (Minecraft 1.12.2) using [WorldEdit's legacy converters](src/compat/datafix/mod.rs). Minecraft handles subsequent schema changes. The legacy step accepts up to 16 MiB of binary NBT in either direction, 64 levels of nesting and 65,536 converted records and text fields combined. The active server provides the component codec for old signs and written books. The [schematic importer](src/extent/schematic/sponge/upgrade.rs) uses this adapter for older Sponge v2 and v3 files with a known Minecraft data version. It upgrades block and biome palettes and inert block and entity records in batches of up to 512 entries or 16 MiB. Each import allows 64 MiB of conversion data in either direction. Files from newer versions are rejected. Sponge v1 and files marked with an unknown version receive no schema conversion.

The [legacy lookup tables](src/compat/datafix/keys.rs) come from `CoreMcDataFixer.java` at EngineHub/WorldEdit `1139169747ba8c7ff164a0e1d4dd6556788eef63` under GPL-3.0-or-later. Run `python3 scripts/generate_datafix_keys.py /path/to/WorldEdit --check` from this example to check the source digest and generated keys. Omit `--check` to regenerate them.

The JVM `FileSystemSnapshotDatabase` accepts local directories and ZIPs. Open a trusted root and keep it, its ancestors and its backups unchanged for the lifetime of the reader. Each query reopens the selected backup. Symlinks and custom archive providers are unsupported. The combined archive adapter currently selects ZIP. One metadata query can return up to 65,536 records or 16 MiB, whichever comes first. The adapter retries once if the initial buffer is too small.

For Java callers with a world directory, `FileMcRegionChunkStore` reads `region/*.mca` and `region/*.mcr`. Use `FileLegacyChunkStore` for pre-region worlds. Their ZIP counterparts read entries in place. Pass a folder name to select one folder explicitly, or an empty string for the ZIP root. Close each store after use. These adapters also require trusted, immutable local backups without symlinks. Optional TrueZIP and TrueVFS providers are unavailable.

Java integrations can select the repository with `LocalConfiguration.initializeSnapshotConfiguration`. Pass an empty directory to clear it. Select the experimental database for the Rust-backed reader. Direct `FolderSnapshot` instances also use this reader for local directories. A caller that passes an already open JDK ZIP filesystem keeps its chosen folder and owns that mount unless it supplies a closing callback.

The older `SnapshotRepository` retains WorldEdit's pluggable date parsers, including the zero-based month in its Calendar parser. It rejects absolute snapshot names, parent traversal and symbolic links. TAR files require optional TrueZIP support and cannot be opened.

Use `Snapshot.getChunkTag` to inspect raw data or `Snapshot.getChunk` to resolve block states through the active platform's registries. For old worlds, conversion calls the platform's data fixer when available. Without one, the JVM adapter supports pre-region chunks, legacy Anvil and the 1.13, 1.16 and 1.18 section layouts. Rust decodes the packed indices and legacy nibbles in bulk. The compatibility stream API preserves the root name and lets Minecraft decode one compound at a time under a separate 64 MiB allocation budget.

For Java `EditSession` callers, `countBlocks` reads the underlying extent. Flush buffered writes before counting if the result should include them. `stackCuboidRegion` scales the offset by the cuboid dimensions. `stackRegionBlockUnits` accepts a block offset and rejects overlaps. `moveRegion` buffers overlap until source removals finish. A failed edit can still leave a committed prefix.

For a connected player, use `WorldEdit.getInstance().getSessionManager().get(player)` on the server thread. Create an edit with `session.createEditSession(player)`, close it to flush writes, then call `session.remember(edit)` to add a nonempty edit to the [shared undo history](#undo-across-worlds). A separately constructed `LocalSession` has its own history.

The live session shares `//limit`, `//timeout`, `//reorder`, `//fast` and `//perf` settings with Rust commands across dimensions. Permission checks can reduce an earlier limit. Set the policy before creating an edit. A nested callback can read settings while a command owns the session, but cannot change them. Use `//reorder multi` for staged placement or `//reorder none` to skip priority stages. Chunk batching can still delay writes in either mode.

Use `/we tz America/New_York` or `session.setTimezone(zone)` to choose the time zone for snapshot date queries. It follows the actor across dimensions. The server JVM resolves daylight saving rules for the date in the query.

The live session also shares the experimental snapshot selection. After `/snap use <name>`, read `session.getSnapshotExperimental()`. Pass a `SnapshotInfo` with a URI from `FileSystemSnapshotDatabase.createUri(name)` to `setSnapshotExperimental` to choose the source for `//restore`. Pass null to return to the newest backup. The command reopens names under the configured backup directory. An unsupported URI cannot select a fallback backup.

A player's `session.getClipboard()` can expose a command copy to a plugin. Call `session.setClipboard(holder)` to supply a replacement or pass null to clear it. Commands observe edits to the current holder on the next invocation. A replaced holder stays detached. On this bridge, use concrete `ClipboardHolder` and `BlockArrayClipboard` objects with a cuboid of up to 1,048,576 cells. For new API transforms, use quarter turns or axis flips. Editing the active holder also preserves an existing oblique rotation from `//rotate`. Block entity data is limited to 1 MiB per tag and 4 MiB per transfer. Biome palettes allow 65,536 keys and 1 MiB of encoded names. The bridge also carries up to 1,024 root entities in a separate 4 MiB stream. Plugin-supplied entities stay detached until an explicit `//paste -e` passes the imported entity checks. When a schematic contains obsolete block entity records or source coordinates, Rust retains those records only for export of untouched cells, with the same 1 MiB per record and 4 MiB combined limits. Replacing a cell also replaces its archived data, even if the block state stays the same. Use native commands for larger copies and irregular selections. A projection that cannot preserve the clipboard fails without replacing the active copy.

The player's `//gmask` and `session.setMask(mask)` share one assignment. Clear it with `//gmask` or `session.setMask(null)`. A Java view of a command mask is valid only on the server thread while that assignment remains active. Fetch a new view after replacing the mask or session. During an edit, let the command test its own mask. Recursive tests of that view and changes to the global mask are rejected. Custom Java masks can be stateful, so Rust invokes them in admission order without caching their results.

Use `/placement` or `//placement` to choose an anchor and offset. For example, `//placement min 2 up` places two blocks above the selection minimum. `here` captures the player’s block position immediately. Java callers should use a fixed `PlacementType.WORLD` offset for that case. Both `/toggleplace` and `//toggleplace` switch between the player and position 1, clearing any offset.

Java callers can pass a legacy `ChunkStore` or an experimental `Snapshot` to the corresponding `SnapshotRestore` constructor. Set the `EditSession` mask first. Construction filters the region and groups up to 16,777,216 accepted positions in Rust, retaining the original JVM objects for callbacks. `restore()` opens each chunk once in first-encounter order. Inspect `getMissingChunks()` and `getErrorChunks()` after each call. The session's change limit can interrupt a restore after earlier writes have succeeded. The caller owns the session and snapshot source.

## Undo across worlds

`//undo` and `//redo` replay each edit in the world where it was made. A missing or replaced level stops replay. The cursor stays at the failed edit. Changes made before an interruption can persist. An explicit player name requires the corresponding additional permission, `worldedit:history.undo.other` or `worldedit:history.redo.other`, even for your own name. Named replay requires an exact, unique name. During the session grace period you can also target a disconnected player by their last visible name. A duplicate name, a replaced session or an expired entry cannot be used for cached replay. Reconnecting clears the cached name. Names longer than 1,024 UTF-8 bytes are unavailable offline. A mod that changes a name during a session can make older Java edits unavailable by name.

A live player's `LocalSession.remember(edit)` and command edits share one undo order. A JVM brush keeps its original `EditSession`, including custom changes. Direct `LocalSession.undo` and `redo` calls can also return a native edit as an `EditSession` for up to 1,048,576 block and biome writes combined. Each transfer page contains up to 65,536 rows. The session retains compact arrays and creates individual changes during iteration. If an edit writes to the same position several times, undo uses its first previous value and redo visits every write with its final value. If a later page fails, the original entry remains available for command replay. Publishing an entry retains its original charge against the session history budget. Block entity data is included, up to 1 MiB per tag and 4 MiB per side including row headers. Biome names share a 1 MiB palette. Use the commands for larger native entries. Direct access rejects them without moving the cursor. Entity changes stay with their original session. Use its undo and redo methods or the history commands. Calling an entity change from an iterator or copying it to another edit cannot replay the stored entities. If a mod interrupts a replay, retry through the original session. Confirmed spawns and removals are skipped on retry.

In the server GameTest, [BrushHistoryLive](gametests/java/dev/rustfabric/worldedit/tests/BrushHistoryLive.java) interleaves a bound brush with `//set`, checks moderator permissions and verifies that a new edit discards the redo branch. [HistoryRejoin](gametests/java/dev/rustfabric/worldedit/tests/HistoryRejoin.java) reconnects a player within the session grace period and checks named undo. Server shutdown clears this history.

## Selection size and coordinate limits

You can inspect a selection larger than the edit budget. Dense edits and irregular `//set`, `//replace`, `//walls` and `//faces` check the bounding box before walking it. The box may contain up to 16,777,216 cells. A thin or hollow shape can still exceed that limit. The block count shown for a cylinder or ellipsoid uses the Java decimal formula and signed 64-bit result. That display value can wrap for enormous radii. It never determines the storage allocation.

`//hollow` uses the selected shape. It reads the bounding box and may check neighbors just outside the box. Its snapshot must fit within the world. **`//smooth` and `//snowsmooth` can change blocks outside the selected shape.** Both work on the entire rectangular height map from the minimum to the maximum X and Z. Snow smoothing can also remove a layer one block above the selected height. These differences follow WorldEdit’s region and height map algorithms.

Shifts of polygons, cylinders, spheres and ellipsoids preserve a signed 32-bit translation when the whole span stays together. A shift that would split an axis between the largest and smallest coordinates fails with `Too many blocks in the operation.` Round adjustments also reject overflows in center and radius arithmetic or cylinder height. These range errors preserve the previous selection. The Java reference can instead wrap a dimension or produce reversed bounds. Polygon height adjustments retain Java's signed arithmetic and clamp the reordered endpoints to the world. A separate invalid horizontal polygon adjustment can still leave an earlier vertical change in place.

`//move` and `//stack` reject overflowing offsets or translated corners before copying, with or without `-s`. This deliberately avoids Java integer wraparound. A move whose entire destination box is outside the world fails before removing source blocks. **A partly clipped move can still clear source blocks whose destinations are outside the world.** Destination masks and edit limits can also leave partial changes. These checks apply to the box, independently of its mask.

Converting a cylinder to a polygon checks the horizontal envelope against the same 16,777,216-cell budget and limits vertex storage to 64 MiB. For conversion to a convex region, three times the square of the prospective vertex count must also fit that budget. The CUI display limit is independent of the stored selection.

## Tool and command limits

- `/brush apply` and `/brush paint` with the `item` operation simulate Minecraft item use directly. **These effects bypass block-change limits, masks and edit history.** A single use can affect later placements or trigger other mods. Test on disposable worlds.
- A WorldEdit CUI handshake or `/we cui` enables selection updates for that connection. The client overlay takes precedence over `//drawsel`. Reconnects require a fresh handshake. On a server where `worldeditcui_protocol` already owns the channel, this example leaves its receiver untouched and cannot provide CUI through that library.

- `//drawsel` draws cuboid selections up to 48 blocks per side using temporary structure block packets. Only the player who selected the region receives these packets. A dimension change or a distant or unloaded anchor can suppress the outline.
- `/brush heightmap` reads trusted files under `config/worldedit/assets`. The JDK image readers support PNG, JPEG, BMP, GIF, WBMP and TIFF. Each file is limited to 1 MiB, with at most 1,024 pixels per side and 262,144 pixels in total. The brush radius cannot exceed 32 even if the configured maximum is larger. Up to four heightmaps can be bound per actor and 32 across the process.
- Java consumers can call `WorldEdit.getAssetLoaders()` to access the configured asset directory. The built-in image loader applies the same file and pixel limits as the brush. The Java heightmap API accepts square sample grids up to 512 pixels across. Each loader caches up to eight successful named loads, expiring after five minutes without access. Use a directory whose owner can keep its ancestors stable during reads. The built-in loader refuses symbolic links.
- `/schem list` displays the default `SPONGE_V3_SCHEMATIC` label for `.schem` files. Two upstream launches used different format labels for the same file. The tooltip identifies the chosen default. Inspect the file itself to check its version.
- `/worldedit report` writes `config/worldedit/report.txt` and replaces a previous local report. It excludes JVM arguments, player identifiers and configured paths. The `-p` option does not upload reports.
- `/cs` and `/.s` check permissions and look up CraftScript names. This build does not execute scripts. `/delchunks` does not queue or delete chunks. `//watchdog` reports that the platform has no hook and leaves tick scheduling unchanged.

## Multi-stage edits

`//reorder multi` queues removals and placements by priority. It snapshots all pending positions before changing supports, even if a transfer ends between a torch and the block holding it. This mode uses additional memory and limits each pending group to 2,097,152 requests and 64 MiB of encoded block-entity data, counting the original and replacement tags together. A generation step or entity operation can commit an earlier group. Undo and redo follow the current reorder setting. For larger groups or oversized history entries, use `//reorder fast` to stream writes.

## Generation and update controls

`//regen` reconstructs a flat world directly from its layers when all columns match and no structure, feature or carver is active. The limit is 256 layer definitions, 4,096 levels of height and 524,288 blocks in the selection bounds. This includes a whole overworld chunk selected with `//chunk`. Masks run in selection order before block placement. A change limit applies across transfer batches and undo covers the completed prefix. Use `-b` to include biomes or `-c` to put the result on the clipboard. Seed overrides are unavailable. Unsupported generators return an error before replacing the clipboard or submitting an edit.

A flat preset containing default vanilla block entity layers uses detached generation, even without decoration. A generated barrel starts empty unless the generator produced a block entity with contents. Regeneration never uses the previous inventory as terrain data.

For vanilla noise terrain and flat presets with block entity layers, active structures, features or carvers, the bounding rectangle may cover up to 16 chunks. Both 8 × 2 and 4 × 4 fit. Long strips reuse the same storage budget. For each generation request, the server retains previously visited chunks that can still affect later requests. If the traversal order would require too many simultaneous dependencies, split the strip into shorter selections. The server checks this before generating any terrain. The world height must be at most 512 and the selection bounds must fit within 524,288 blocks. The generator builds fresh protochunks in memory through the features stage. It visits requested chunks in region order. Overlapping generation windows share the same neighboring protochunks, so the next request sees earlier decorations. An incomplete chunk list aborts the operation. It does not open storage or load the corresponding live chunks. The server applies the result through normal edit history or, with `-c`, replaces the clipboard. A feature that needs a live level, entity insertion or an external chunk aborts capture before the edit starts. Waits for the game's generation jobs have a shared 12-second deadline. Synchronous Minecraft feature callbacks can take longer. The next request cannot start until all accepted asynchronous work has finished.

Use `//timeout 10` to set the session expression timeout in milliseconds. Run `//timeout` to restore the configured default. The expression evaluator checks time while executing a program. A large region can take longer than a single evaluation.

Use `//forest oak 5` to plant trees on the selected surface. Use `//feature oak` to try a single configured feature at the placement position. Minecraft plans either operation on the server thread. Rust then applies the captured states and block entity tags through the session masks and history. A tree or feature can extend outside the selection. Both commands use the same adapter. It accepts a limited set of world operations and rejects requests for live chunks, the live level and existing block entities. Explicit placements use the current world’s brightness for snow and mushroom checks. Each plan holds up to 65,536 write attempts and 4 MiB of block entity records, with at most 1 MiB per tag. Repeated positions, unchanged blocks and the final writes of generated block entity data each count toward the plan and edit limits. An oversized plan is rejected before applying its writes. A generator can read its proposed writes before masks run. This can change decisions made by decorated trees and other features. Generators that require unsupported world access cannot be placed.

`//perf` shows the five controls supported by the Fabric platform. For example, `//perf neighbors off` can leave redstone lamps unpowered. Use `//perf neighbors on` to restore notifications for subsequent edits. Undo and redo use the current settings. Minecraft still performs its own light checks when opacity or emission changes. The lighting control governs WorldEdit's additional check. Even with entity path updates disabled, ticking chunks still send changes to players. The hidden network and point-of-interest settings do not suppress these mandatory operations in this port.

`//fast` is deprecated upstream. In this WorldEdit version it leaves internal effects enabled, so repeating `//fast` can report enabled again. Use the named controls to change individual settings.

Use `//structure buried_treasure` to plan a structure in the chunk containing the placement position. Minecraft chooses the height. Structure placement shares the generation restrictions above and caps each bounding box at 256 chunks. Pieces that need chunk storage, entity spawning or live post-processing cannot be placed. The structure manager and its index are temporary. Only captured block states and block-entity tags reach the world and history.

Use `/we reload` to reread the supported settings in `worldedit.properties`. Existing tools, clipboards and undo history remain available. Use `/we trace active` to report a representative block or biome write rejected by a global or brush mask. Rejections at the same location can report both actions. Above 262,144 attempts or 4,096 groups of 64 × 256 × 64 blocks, the diagnostic reports the first rejection to limit memory use. Copy-only commands report an unused extent. Unchanged untagged block writes can report SideEffectExtent in fast and none modes. Mask failures appear first when both messages apply. Entity actions and other extent diagnostics are still missing.

Java callers may pass an explicit local path to `PropertiesConfiguration` or a directory to `CoreMcConfiguration`. Loading that file fills in missing defaults and saves repaired values. Keep the parent directories stable during the call. This adapter rejects symbolic links and reads regular files up to 1 MiB. It preserves previously loaded settings if a malformed escape interrupts parsing.

The live Fabric platform reads the server configuration through Rust on the owner thread. A detached reload fails without writing a standalone file. Java fields expose settings for compatibility. They do not grant permissions, enable scripts, consume inventory or relax file access rules.

## Command help

Players with the help permission can use `//help set`, `/worldedit help` and `//help -s brush`. Lists show the available handlers permitted for that actor. Some entries offer only part of the upstream operation. Descriptions are in English and refer to the upstream behavior. Some options described by the source still have limitations in this port.

The example includes a generated projection of the WorldEdit command descriptions and defaults. Ordinary builds use the checked-in projection. To verify it, run the [stock catalog observer](../../tests/worldedit-server/README.md) from the repository root with the pinned Fabric WorldEdit release, then check the canonical documentation digest.

```sh
out=target/worldedit-help
RUST_FABRIC_WE_HELP_METADATA=1 python3 -B tests/worldedit-server/run.py --stock --catalog --out "$out"
python3 -B examples/worldedit/scripts/generate_help.py "$out/catalog.json" --check
```

The observer requires an unused output directory. Omit `--check` to regenerate the Rust table. The generator rejects catalogs from a different schema or with different descriptions.

## Registry fields and historical item numbers

The Java adapters expose the field names and deprecated aliases for block, item, entity and biome types, plus block and item categories. Each class resolves its fields against the active registry on first use. The generator pins lookup keys. Numeric IDs and tag membership come from the server. A missing category returns a lazy handle without registering a synthetic key.

The WorldEdit compatibility tables map historical item numbers such as `271:0` to resource keys and block numbers such as `17:4` to block states. Resolve those names in the running server registry. Registry assignments can vary between servers.

The tables are part of this GPL example. Ordinary builds need no generator or source checkout. Maintainers can reproduce them with Python 3 and the pinned EngineHub source named above. Set `WORLDEDIT_SOURCE` to the checkout root and run these checks from the Rust workspace. Omit `--check` to write the generated files.

```sh
python3 -B examples/worldedit/scripts/generate_registry_types.py "$WORLDEDIT_SOURCE" --check
python3 -B examples/worldedit/scripts/generate_legacy_items.py "$WORLDEDIT_SOURCE" --check
python3 -B examples/worldedit/scripts/test_generate_legacy_items.py
```
