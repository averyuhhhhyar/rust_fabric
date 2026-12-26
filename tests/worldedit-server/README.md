# WorldEdit Fabric command tests

Run the same player commands on two fresh Minecraft 26.4.1 installations. The reference is the [WorldEdit 7.4.7-beta-01 Fabric release](https://modrinth.com/plugin/worldedit/version/Fgorsc3u) from [EngineHub revision 113916974](https://github.com/EngineHub/WorldEdit/tree/1139169747ba8c7ff164a0e1d4dd6556788eef63). The runner verifies its SHA-512 before launch. The candidate can be any trusted Fabric JAR with the mod ID `worldedit`. Both runs use the workspace's pinned production loader, Fabric API and managed JDK.

## Run a comparison

From the repository root, use Python 3.11 or newer. The first run can fetch the pinned reference. Use `--stock path/to/reference.jar` to supply it yourself and `--offline` once dependencies are cached. Each output path must be new. Only run one Minecraft process at a time.

```bash
suite=tests/worldedit-server
out=target/worldedit-check
python3 "$suite/run.py" --stock --out "$out/java"
python3 "$suite/run.py" --jar "$candidate" --out "$out/rust"
python3 "$suite/compare.py" "$out/java" "$out/rust" --json "$out/diff.json"
python3 -m unittest discover -s "$suite"
```

By default the runner uses Fabric GameTest. For a dedicated server, first read the [Minecraft EULA](https://aka.ms/MinecraftEULA). If you accept, add `--host dedicated --eula-accepted` to **both** launches and use new output directories. The dedicated server binds to the IPv4 loopback address on an ephemeral port, keeps authentication and the whitelist enabled, and disables RCON, query, status and external player slots. The runner creates the EULA file only in the disposable dedicated installation. Pass `--keep-game` to retain the installation under the output directory for investigation.

The command script preserves each slash. Each section clears blocks in a 41 × 41 × 41 area centered at (32, 160, 32) and starts fresh player sessions. Biomes, entities and on-disk files persist between sections. Run sensitive probes in separate installations. An unprefixed command comes from the first operator. Prefix with `other` for a second operator or `guest` for an unprivileged player. Prefix with `complete` to request Brigadier suggestions, for example `complete guest //se`. Use trusted scripts only.

| Script | Observations |
| --- | --- |
| [commands.txt](commands.txt) | Permissions, selections, patterns, masks, history, clipboard, geometry, fills, schematics, block entities, tools, parsing, completion text and replacement ranges |
| [extended.txt](extended.txt) | Reversed corners, nested commands, invalid radii, property masks, chests with items, holes, overlapping movement, wand variants and biome history |
| [interop.txt](interop.txt) | Load an external Sponge schematic, paste, undo, redo, save, reload and paste again |

For the second matrix, rerun both JARs with `--commands "$suite/extended.txt"`. For the third, start with each JAR's `rf_fixture.schem` from the default script and test interoperability in both directions.

```bash
python3 "$suite/run.py" --stock --commands "$suite/interop.txt" \
  --schematic "$out/rust/rf_fixture.schem" --out "$out/java-import"
python3 "$suite/run.py" --jar "$candidate" --commands "$suite/interop.txt" \
  --schematic "$out/java/rf_fixture.schem" --out "$out/rust-import"
python3 "$suite/compare.py" --roundtrip "$out/java-import" "$out/rust-import"
```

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

The pinned tree has 175 handlers, 422 complete spellings including nested aliases and 132 command-specific switches. The alias and guest suites each probe every spelling. The flag suite applies one switch at a time to its canonical command. The generator keeps required parent arguments in front of subcommands and includes a parent as a separate handler if its subcommand is optional. Review the scripts before running them against a new release.

`coverage.json` records the catalog digest, exact script digests, line numbers, permission metadata and inputs. Keep the copied `catalog.json` beside `coverage.json`. The comparator regenerates all probe paths, switches, values and counts from that catalog, then separates probe outcomes from setup commands such as selecting corners. The probes use a real dispatcher with fresh players per group. Variants in one group share their selection and clipboard. They can observe effects from earlier variants. Guest probes omit operator setup. A rejected command remains a coverage gap even when both sides emit the same rejection.

These are bounded samples. Scripts use missing local files or destinations for external operations. The upload flag of `/worldedit report` is probed through completion only. The runner preserves `trace.raw.jsonl` whenever it replaces the disposable installation path with `<game>`. Other text, including version and time-dependent output, remains subject to comparison.

## What a passing result means

The test mod connects real server players through in-memory channels, enters commands through Minecraft's server dispatcher and observes outgoing system chat packets. Each row in `trace.jsonl` includes chat text, styled spans including click and hover metadata, player position, serialized item stacks and a SHA-256 digest of the exact occupied coordinates and block states in the test area. Block entity data and a biome digest are compared separately. The comparison merges adjacent runs of identical styles and accepts named colors and their RGB equivalents. A count in chat may include duplicate writes. For example, the reference reports 312 writes for `//sphere gold_block 3` and changes 179 distinct positions. The tests check both.

The comparison rejects mismatched inputs, incomplete traces, changed output files and differences in any checked observation. The interop option allows the two input files to differ while requiring the same script and behavior. Schematic bytes can contain metadata such as creation time, so the tests compare loaded content and output filenames. A passing comparison covers these commands and the observed area. It cannot certify every command, networking behavior, rendering, file format or blocks outside the area. Keep raw logs, generated game files and downloaded JARs in ignored output directories.

## Run the upstream tests

[Replay the upstream JUnit and jqwik suites](upstream/README.md) separately. This checks test discovery, implementation class origins and binary compatibility in addition to player-visible behavior.
