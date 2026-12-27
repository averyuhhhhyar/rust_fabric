# WorldEdit Fabric command tests

Run the same player commands on two fresh Minecraft 26.4.1 installations. The reference is the [WorldEdit 7.4.7-beta-01 Fabric release](https://modrinth.com/plugin/worldedit/version/Fgorsc3u) from [EngineHub revision 113916974](https://github.com/EngineHub/WorldEdit/tree/1139169747ba8c7ff164a0e1d4dd6556788eef63). The runner verifies its SHA-512 before launch. The candidate can be any trusted Fabric JAR with the mod ID `worldedit`. Both runs use the workspace's pinned production loader, Fabric API and managed JDK.

The test runners accept `--cli /absolute/path/to/cargo-fabric` to reuse a
trusted CLI built from this checkout. By default they run `cargo fabric`.
Add `--offline` to use prepared dependencies. The core and caller replays
need only the managed JDK. The launcher also resolves managed Gradle,
and the upstream build uses WorldEdit's wrapper. The Bukkit fixture
still runs its Rust tests and builds its own native library.

## Check a Linux release

For a local Rust candidate built with `cargo fabric build -p worldedit --target linux-x86_64`, keep the adjacent `.bindings.json` receipt and run `python3 tests/worldedit-server/check_release.py "$candidate"` from the same checkout. This offline check prints the verified JAR SHA-256. It compares notices, native checksum, Java class owners and archive contents with the sources and receipt. Use only trusted builds. A matching receipt cannot authenticate an externally supplied pair. The launch checks and upstream replay still apply.

The [WorldEdit manifest](../../examples/worldedit/Cargo.toml) selects
the optional Java libraries used by its adapters. When LinBus is enabled,
the check verifies all 113 original class names and bytes plus the GPL notice.
When the custom style serializer is enabled, it checks the 83 relocated
Text API classes, the six relocated serializer classes and both MIT notices.
The local Java source and the build receipt must account for
`StyleSerializer.class`. Minecraft supplies Gson. The mod must not contain
a copy. See [packaging](../../README.md#relocated-java-libraries) for the
metadata options and [LinBus](../../README.md#bundling-linbus) for source
and licensing details.

## Build a local Java reference

To compare against unmodified upstream source, use [the pinned checkout](upstream/README.md) and the managed JDK. The following example assumes a prepared checkout and dependencies. The build invokes the upstream Gradle wrapper and its Fabric `shadowJar` task. Use fresh output directories outside the checkout. Keep the JAR, build log and `source.json` together. Only use your own trusted build directory. Its hashes detect changes after the build and cannot authenticate files supplied by others.

```bash
suite=tests/worldedit-server
out=target/worldedit-source-check
python3 "$suite/upstream.py" --build-reference --offline --source "$WORLDEDIT_SOURCE" --out "$out/build"
python3 "$suite/upstream.py" --offline --source "$WORLDEDIT_SOURCE" --source-build "$out/build" --out "$out/replay"
python3 "$suite/run.py" --offline --host singleplayer --source-build "$out/build" --out "$out/java"
python3 "$suite/run.py" --offline --host singleplayer --jar "$candidate" --out "$out/rust"
python3 "$suite/compare.py" --source-build "$out/build" "$out/java" "$out/rust" --json "$out/diff.json"
```

Use the same host, commands and cache options on both sides for the dedicated tests described below. For an independent release control, run `--stock` with the same settings and supply that result as the second directory after the source-built run. Keep the original full source test run separate from the distribution replay, which only covers core and Fabric. Without `--source-build`, comparisons continue to require the pinned release as the first run.

## Run a comparison

For movement regression tests, add `--commands "$suite/navigation.txt"` to each dedicated run. The embedded peer acknowledges only the latest teleport in each outbound batch and aborts on repeated corrections. This covers navigation through walls, aiming, blocked ceilings and `/ascend 0` followed by `/descend -1` across several levels.

From the repository root, use Python 3.11 or newer. The first run can fetch the pinned reference. Use `--stock path/to/reference.jar` to supply it yourself and `--offline` once dependencies are cached. Each output path must be new. Only run one Minecraft process at a time. In a shared checkout, the runner uses the trusted queue script configured by `RF_MC_QUEUE`, or the local `.rf-dev/mc_queue.py` when present. It reserves the game lane through process exit, including failed launches. Without a configured queue, standalone CI must serialize launches itself.

Both singleplayer and multiplayer start a client. A server-only reservation rejects either host before tool lookup. For nested launches, the queue must provide `reserve_launch(label, kind)` for `client` and `server`. Timed trials pass `benchmark=True` to request an exclusive lane in the same call. The context manager should hold the shared launch lock through process exit and yield the file descriptors to pass to the launcher.

```bash
suite=tests/worldedit-server
out=target/worldedit-check
python3 "$suite/run.py" --stock --out "$out/java"
python3 "$suite/run.py" --jar "$candidate" --out "$out/rust"
python3 "$suite/compare.py" "$out/java" "$out/rust" --json "$out/diff.json"
python3 "$suite/watch.py" --offline
python3 -m unittest discover -s "$suite"
```

Set `RUST_FABRIC_TEST_ROOT` to an existing, absolute, job-owned directory to place the disposable installation there. The verified reference cache stays under `target/worldedit-server`. Keep `--out` on persistent storage for logs and observations. With `--keep-game` the installation stays under `--out` regardless of the override.

A Linux queue may set `RF_GAME_LIFETIME` for one launch. It points to an empty, private lease file. The scheduler holds byte zero until it exits the launch guard. The test JVM claims byte one before announcing readiness and retains it through JVM shutdown. It exits if the owner disappears. The scheduler must check both bytes together before reclaiming an inactive lease and refuse a conflicting launch while either is held. A failed attempt requires a fresh lease. The guard starts at Fabric prelaunch, so process checks still cover the earlier loader startup.

The QA launcher caps combined game output at 8 MiB. On overflow or timeout it signals only this run's test JVM through its private watch directory. The game gets five seconds for ordinary shutdown before forced exit. Any aborted run is excluded from comparison. The separate `watch.py` checks use disposable JVMs and the managed JDK, including cancellation before startup and a stalled shutdown hook.

By default the runner uses Fabric GameTest. For a dedicated server, first read the [Minecraft EULA](https://aka.ms/MinecraftEULA). If you accept, add `--host dedicated --eula-accepted` to **both** launches and use new output directories. The dedicated server binds to the IPv4 loopback address on an ephemeral port, keeps authentication and the whitelist enabled, and disables RCON, query, status and external player slots. The runner creates the EULA file only in the disposable dedicated installation. Pass `--keep-game` to retain the installation under the output directory for investigation.

For Linux GameTest and dedicated servers, add `--shared-server-cache PATH` to both launches to reuse verified server libraries. Supply an existing absolute directory owned by the current user with mode `0700`, separate from the game directory. The final path component must be a real directory. The run plan records the cache mode and includes the server manifest and Gradle helper in its fixture digest. Each run still gets a fresh world and configuration. On Linux, running these fresh servers with `--offline` requires a shared cache because the Fabric installer can download files independently of Gradle.

The command script preserves each slash. Each section clears blocks and restores the original biomes in a 41 × 41 × 41 area centered at (32, 160, 32) and starts fresh player sessions. Entities, console sessions, on-disk files and edits outside the sampled area can persist between sections. Run sensitive probes in separate installations. An unprefixed command comes from the first operator. Prefix with `other` for a second operator or `guest` for an unprivileged player. Use `console` for a command sent by the dedicated server. Console rows have no inventory or position, and cannot send click or completion packets. Prefix with `complete` to request Brigadier suggestions, for example `complete guest //se`. Use `click left 31 160 34 north` or `click right 33 161 34 north` to simulate a main-hand interaction with a reachable block. Left clicks send start and abort destroy packets. Right clicks send a use-item-on packet. The face defaults to `up`. Prefix clicks with `other` or `guest` in the same way as commands. The harness waits one server tick between clicks. Use trusted scripts only.

| Script | Observations |
| --- | --- |
| [commands.txt](commands.txt) | Permissions, selections, patterns, masks, history, clipboard, geometry, fills, schematics, block entities, tools, parsing, completion text and replacement ranges |
| [quoted.txt](quoted.txt) | Quoted arguments, invalid escapes, supplementary characters and suggestion ranges for patterns and item searches |
| [extended.txt](extended.txt) | Reversed corners, nested commands, invalid radii, property masks, chests with items, holes, overlapping movement, wand variants and biome history |
| [interop.txt](interop.txt) | Load an external Sponge schematic, paste, undo, redo, save, reload and paste again |
| [edge-cases.txt](edge-cases.txt) | Malformed arguments, expressions, wand clicks, unbound tools, mixed air states, section boundaries and initially unloaded terrain on both sides of the origin |

The stock parser reads an invalid escape as one UTF-16 code unit. A supplementary character after a backslash can therefore leave an isolated high surrogate in the error message. The recorder writes isolated surrogates as JSON escapes, preserving the exact message and style spans in the UTF-8 trace. Valid character pairs stay intact.

Generate one [direction matrix](directions.py) at a time with
`python3 "$suite/directions.py" yaw > "$out/yaw.txt"`. Use that same file with
`--commands "$out/yaw.txt" --host dedicated` for both runs and compare the transcripts.
Repeat for `pitch`, `selection`, `clipboard`, `placement` and `console`. Keep trailing
spaces intact. Each script requires the reference to shift one block south and undo
the edit. The dedicated operator fixture sets yaw and pitch directly and checks their
float bits before dispatch. Selection edits are revealed by filling and undoing the
selection. The placement matrix equips the brush without clicking. These are server
dispatcher tests and do not exercise camera input or network command entry.

Use [reorder-multi.txt](reorder-multi.txt) on a dedicated server to check reported counts and the resulting blocks separately. In multi-stage mode, stock WorldEdit counts 54 face writes and 36 wall writes on a 3 × 3 × 3 stone cuboid built from air, including repeated visits. Repeating either command over stone reports zero. The bed cases check that undo restores both halves before and after redo. The final three groups check partial edits at limits of 65,536 and 65,537 and an unrestricted edit of 68,921 blocks, each followed by undo.

Run [move-overlap.txt](move-overlap.txt) with both implementations on each of the `dedicated` and `singleplayer` hosts. Compare each host separately. The player moves a stone and glass pair one block east and back west. Undo and redo must recover the exact before and after volumes. A third move hits a two-block change limit. Compare which blocks changed before the rejection and what undo and redo restore. On singleplayer, the client must receive the server state and messages.

Run [drawsel.txt](drawsel.txt) with `RUST_FABRIC_WE_SELECTION_PACKETS=1` and `--host dedicated` on both launches. During commands and clicks the recorder captures outgoing block updates and block entity data for all fixture players. It compares recipient, dimension, position, block state or entity type, complete tag and packet order. This includes restoration of the original block, two operators sharing a world, guest and console requests, dimension changes and the 48-block size and 32-block offset limits. An update from another thread invalidates the capture before the observer can read any game state. The test checks synchronous sends on the server. It does not measure delivery or rendering on a remote client.

Run [cui-protocol.txt](cui-protocol.txt) and [cui-shapes.txt](cui-shapes.txt) with the same packet capture settings. The recorder sends a fixed set of version announcements through the registered `worldedit:cui` PLAY decoder. It records the destination player, dimension, UTF-8 text and exact serialized payload bytes of every CUI response. The scripts check silent peers, malformed and repeated handshakes, a replacement connection with the same player ID and selection changes across shape types. They use in-memory server connections and do not open a game client.

Use [paging.txt](paging.txt) on a dedicated server to verify biome restoration between sections and compare console pagination of biome names and a selection with 23 different blocks.

Generate `python3 "$suite/resize.py" > "$out/resize.txt"` and pass the same file with `--commands "$out/resize.txt" --host dedicated` on both sides. The script checks ellipsoid, cylinder, sphere, polygon and four-point convex selections. It compares size and air counts after each resize, including failed polygon adjustments that can leave a partial change. Each group starts with a counted fill and undo. Full-height expansion runs last with only a size query afterward.

Run [selector-order.txt](selector-order.txt) on a dedicated server to check when a world override replaces the actor’s selection. After returning from the Nether, `//size` still reports the original sphere after a read or a malformed `//pos1` argument. A valid `//pos2` reaches the selector and clears the old region even if the cylinder or sphere has no center and rejects the radius. A second operator checks that this state belongs to one player.

Use [placement.txt](placement.txt) on a dedicated server to compare player and console placement, world selection, reversed corners, arithmetic overflow, permissions and completions. The remote positions are selection inputs only. Keep block edits near the origin.

[language.py](language.py) generates a separate set of command and completion probes. It preserves trailing spaces, repeated separators, open quotes, mixed case and supplementary Unicode characters. After running the default stock script, try both JARs with the same reference schematic and an intentionally invalid filename. The stock rejection is a useful control for error handling. This probe does not demonstrate successful loading.

```bash
python3 "$suite/language.py" > "$out/language.txt"
options=(--commands "$out/language.txt" --schematic "$out/java/rf_fixture.schem" --unicode-schematic)
python3 "$suite/run.py" --stock "${options[@]}" --out "$out/java-language"
python3 "$suite/run.py" --jar "$candidate" "${options[@]}" --out "$out/rust-language"
python3 "$suite/compare.py" "$out/java-language" "$out/rust-language"
```

For the second matrix, rerun both JARs with `--commands "$suite/extended.txt"`. For the third, start with each JAR's `rf_fixture.schem` from the default script and test interoperability in both directions.

```bash
python3 "$suite/run.py" --stock --commands "$suite/interop.txt" \
  --schematic "$out/rust/rf_fixture.schem" --out "$out/java-import"
python3 "$suite/run.py" --jar "$candidate" --commands "$suite/interop.txt" \
  --schematic "$out/java/rf_fixture.schem" --out "$out/rust-import"
python3 "$suite/compare.py" --roundtrip "$out/java-import" "$out/rust-import"
```

## Parser and suggestion ranges

Generate the paired command script with `python3 "$suite/parser_ranges.py" > "$out/parser-ranges.txt"`. Supply the resulting file to both dedicated runs via `--commands`. Each input first requests a Brigadier completion and then executes through the server dispatcher. The suite includes unterminated quotes, escapes, supplementary characters, tabs, spaces, 512-unit input windows and batches near 64 tokens. The long inputs use the in-memory dispatcher and do not exercise client packet limits.

Traces preserve the aggregate completion range, including empty result sets, plus each suggestion’s range, text, applied command and plain tooltip when present. The comparator checks the applied command independently in UTF-16 units. This fixture tests command behavior. Replay the original parser and CommandUtil tests separately for direct JVM API coverage.

## Enumerate commands from the running reference

`--catalog` compiles a small observer against the stock JAR only. It reads the installed Piston tree in a GameTest after startup. Keep this launch separate from candidate and dedicated launches. The runner never puts stock classes on the candidate's classpath.

```bash
python3 "$suite/run.py" --stock --catalog --out "$out/catalog"
python3 "$suite/matrix.py" "$out/catalog/catalog.json" --out "$out/matrix"
for scope in alias guest flag; do
    python3 "$suite/run.py" --stock --commands "$out/matrix/$scope.txt" \
        --out "$out/stock-$scope"
    python3 "$suite/run.py" --jar "$candidate" --commands "$out/matrix/$scope.txt" \
        --out "$out/port-$scope"
    python3 "$suite/compare.py" "$out/stock-$scope" "$out/port-$scope" \
        --coverage "$out/matrix/coverage.json" --json "$out/$scope.json"
done
```

For a smaller run, pass `--scope core-edits` to `matrix.py`. This omits both scripting commands, regeneration, watchdog, chunk deletion, schematic deletion and sharing, and environment reports. The pinned subset has 178 handlers, 403 spellings and 128 switches. The original catalog stays intact. The coverage file records the omitted handlers and full counts, and the comparator checks the subset against that catalog. The default `--scope full` still generates all probes.

For a separate English help catalog, run the observer with `RUST_FABRIC_WE_HELP_METADATA=1`. Its `catalog.json` contains `schema` set to `1` and a `commands` array. Each command includes its plain-text description and footer. Each argument or flag includes its description. Subcommand groups contain their own command entries. The observer renders the text with WorldEdit’s US English locale. Use the default command array above for matrix generation.

```bash
RUST_FABRIC_WE_HELP_METADATA=1 python3 "$suite/run.py" --stock --catalog --out "$out/help"
```

The pinned tree has 186 handlers, 422 complete spellings including nested aliases and 132 command-specific switches. The alias and guest suites each probe every spelling. The flag suite applies one switch at a time to its canonical command. The generator keeps required parent arguments in front of subcommands and includes a parent as a separate handler if its subcommand is optional. Review the scripts before running them against a new release.

`coverage.json` records the catalog digest, exact script digests, line numbers, permission metadata and inputs. Keep the copied `catalog.json` beside `coverage.json`. The comparator regenerates all probe paths, switches, values and counts from that catalog, then separates probe outcomes from setup commands such as selecting corners. The probes use a real dispatcher with fresh players per group. The per-handler totals require a match for every setup command and probe in that group. Variants in one group share their selection and clipboard. They can observe effects from earlier variants. Guest probes omit operator setup. A rejected command remains a coverage gap even when both sides emit the same rejection.

These are bounded samples. Scripts use missing local files or destinations for external operations. The upload flag of `/worldedit report` is probed through completion only. The runner preserves `trace.raw.jsonl` whenever it replaces the disposable installation path with `<game>`. Other text, including version and time-dependent output, remains subject to comparison.

## Player interactions and section reads

Use `python3 "$suite/placement_origins.py" > "$out/origins.txt"` to generate a dedicated script for all eight selection types. Pass `--commands "$out/origins.txt" --host dedicated` to each launch. The script queries minimum, maximum and primary placement before and after shifting and resizing. Each copy is followed by `//size -c` to expose its origin without pasting. The reference must copy successfully at every step and match the initial four-point placement controls.

Run `--commands "$suite/edge-cases.txt" --host dedicated --eula-accepted` with each JAR if you have accepted the Minecraft EULA. The script depends on the dedicated superflat terrain at Y = −64. It copies block states from distant chunks into the observed volume to check otherwise invisible reads, then exercises undo and redo. The first access and repeated accesses use the same coordinates. No deliberate chunk unload occurs between those reads.

These correctness tests disable random ticks to stop covered grass from decaying between observations. Scheduled ticks, command callbacks and player interactions remain active. Keep normal random ticks enabled for performance measurements.

## Connected player tests

Run both JARs sequentially on a graphical host. The ordinary player launches use the integrated server. To exercise a dedicated server over loopback, replace `singleplayer` with `multiplayer` and add `--eula-accepted` to both launches after accepting the Minecraft EULA. Keep results from different hosts in separate directories.

```bash
python3 "$suite/run.py" --host singleplayer --stock --out "$out/client-java"
python3 "$suite/run.py" --host singleplayer --jar "$candidate" --out "$out/client-rust"
python3 "$suite/compare.py" "$out/client-java" "$out/client-rust"
```

The Fabric client test sends [commands and clicks](connected.txt) using Minecraft's connection and interaction manager. It records inbound client messages independently of outgoing server packets. It requires the inventory and block states in the observed volume to converge on the client after every operation. The multiplayer test uses Fabric's offline test server on IPv4 loopback with one whitelisted player. The standalone dedicated host keeps normal authentication.

Custom client scripts start with `[connected]` and use that single player for every action. Prefixes for other actors and completion requests apply only to the server harness. The reference WorldEdit session saver can take about a minute to exit after disconnect. The test allows that non-daemon worker to finish normally before closing the client.

The client fixtures request 1920×1080, render distance 16, simulation distance 12, unlimited FPS and disabled VSync. GameTest controls time and world generation. Use these runs for correctness only.

## What a passing result means

The test mod connects real server players through in-memory channels, enters commands through Minecraft's server dispatcher and observes outgoing system chat packets. Each row in `trace.jsonl` includes chat text, styled spans including click and hover metadata, player position, serialized item stacks and a SHA-256 digest of the exact occupied coordinates and block states in the test area. Block entity data and a biome digest are compared separately. The comparison merges adjacent runs of identical styles and accepts named colors and their RGB equivalents. A count in chat may include duplicate writes. For example, the reference reports 312 writes for `//sphere gold_block 3` and changes 179 distinct positions. The tests check both.

The comparison rejects mismatched inputs, incomplete traces, changed output files and differences in any checked observation. The interop option allows the two input files to differ while requiring the same script and behavior. Schematic bytes can contain metadata such as creation time, so the tests compare loaded content and output filenames. A passing comparison covers these commands and the observed area. It cannot certify every command, networking behavior, rendering, file format or blocks outside the area. Keep raw logs, generated game files and downloaded JARs in ignored output directories.

## Run the upstream tests

[Replay the upstream JUnit and jqwik suites](upstream/README.md) separately. This checks test discovery, implementation class origins and binary compatibility in addition to player-visible behavior.
