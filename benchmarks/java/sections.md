# Measuring chunk section reads

Run the [command fixture](../../docs/server-commands.md#verification) first. The server tests exercise both array and native transfers, including world bounds and the mapping from game states to IDs. The timing run then isolates the Java portion of a read. It invokes the packaged methods on the server thread using typed method handles, resolved once during class initialization. No benchmark classes are embedded in the mod.

## Reproduce a comparison

Use an unused output directory on a local drive. These examples assume a Linux x86-64 host. Select the matching platform on another OS. Replace the JAR name with the actual output if its version has changed.

```sh
cargo fabric test -p commands-fixture --server -F transfers
cargo fabric build -p commands-fixture --target linux-x86_64 -F transfers
python3 benchmarks/java/sections.py \
  --jar target/fabric/commands-fixture-0.1.0-linux-x86_64.jar \
  --out target/section-timing --forks 6 --warmup .3 --seconds .5
```

Keep the `.bindings.json` file beside its JAR. The script checks the archive SHA-256, platform list, host compatibility, portable release profile and compiler overrides. It records the receipt and native binary hashes, then rejects a trial if the final inputs differ from the initial ones. Use the standard release build shown above.

The script stages an isolated Loom project and uses Cargo Fabric's JDK and Gradle. Pass `--offline` after caching all dependencies. Run on an idle system with no other Minecraft tests or compilation. Each fork runs a fresh GameTest server with the same level seed. Profiles `jit`, `gc`, `jfr` and `nmt` use separate output directories and should be interpreted separately.

## Workloads

| Case | Control | Candidate |
| --- | --- | --- |
| Loaded volume | Original loop over a reusable position, bounds check, world getter, state ID and store | Generated `ServerCommands.readLoaded` with chunk and palette checks |
| Detached section | Read every local position and store its raw state ID | Generated `SectionRead.clip` covering the full section |

Volumes use fixed section-relative start coordinates and range in size from a single cell to 128 × 64 × 128. They include the cost of the loaded-chunk guard. The control warms the chunk cache before timing. The preflight checks that each packaged reader accepts the loaded region. A candidate can still choose the ordinary single-point path deliberately. The palette cases use real Minecraft storage detached from world mutations, with uniform stone, uniform cave air, alternating layers and stripes, and sparse dirt. Raw palette reads preserve cave air. Loaded world reads follow the game's all-air behavior.

All timed paths write the same confined native segment. The harness checks every output byte against the original before and after timing, and reads a changing output position in each invocation. It rotates order across JVMs and checks that each variant appears equally often in every position. The server runs one comparison per GameTest tick so each case finishes before proceeding to the next. See [the measurement guide](README.md#run-a-generated-adapter-or-a-game-fixture) for the report fields.

The reported times exclude command parsing, JNI, Rust processing, chunk loading, lighting and mutations. Use matched end-to-end workloads to assess their impact. The build and game launch overhead appears in the fork elapsed time only. Retain the JSONL, log and environment files with results.

## Qualification

A six-fork diagnostic on Temurin 25.0.5.1, Linux x86-64 and Minecraft 26.4.1 compared 12 pairs of paths per server. Both required GameTests passed in each server. Every inspected volume and palette matched. A workstation disk guard rejected this timing set. Fourteen of the 144 timed intervals overlapped periods exceeding its 15% one-second disk busy limit even though mean disk busy was 2.16%. The logs, worlds and measurement files used a RAM filesystem. The individual source of the physical I/O could not be isolated in this run. Retain the full set for diagnostics and run a separate clean comparison before making performance claims.

The diagnostics motivated checking two possible regressions. Single-block reads pay the loaded-section checks for just one value. Alternating blocks do not benefit from remembering only the previous state. Check those alongside homogeneous, layered and sparse sections to avoid tuning for a single distribution.

### Paired reader and registry controls

Supply `--previous /path/to/the/older.jar` to compare two real release JARs in the same server. Keep each JAR and its `.bindings.json` receipt together. The runner checks the selected API, compiler policy, native bytes, recorded JAR hash and namespace before launching. Rechecking the artifacts after the run catches replacement during testing. Only the candidate mod loads into Fabric. A dedicated class loader defines the previous `ServerCommands` and `SectionRead` classes without a second mod or native initialization. The harness binds the same signatures on both versions. This isolates Java work at the cost of a class loader difference. Use a separate launch for differences involving initialization, registration or native code.

The general run includes single-column volumes and the real item catalog. Each server builds three reverse indexes over its own game objects. They compare boxed reference identity, a primitive identity map and a checked translation from game raw ID to catalog ordinal. Empty, out-of-range and stale assignments must reject the lookup. The guarded translation is a measurement control. Returning an absent result after a valid remap would lose catalog entries. Keep direct identity until the table can be rebuilt safely or the caller can fall back to an equivalent lookup.

A full paired run on the same host and JDK passed both required GameTests on each of six servers. The harness checked 1,686 item identities per server. The I/O guard rejected all timing evidence from that run. Thirty-three of 288 rows touched one-second windows over 15% disk activity. Across the timed windows the whole device averaged 2.54% busy and the cgroup spent 0.16% of elapsed time stalled for I/O. The monitored benchmark process group registered no physical writes during those windows. The device recorded 192.44 MiB of writes and an idle six-second control recorded another 20.14 MiB. No single writer was identified.

### Focused replication

`--focused` selects four real palette patterns and a single loaded cell. The two-state reader and point fallback affect those paths directly. The test includes long runs of identical states, alternating states, sparse changes and a uniform control. The scope was fixed in advance of measuring it. Each paired run rotates the old reader, candidate and ordinary loop, then reverses order for the second rotation. Use six forks for full balance and review all controls before making a decision. Example command for the short local qualification run follows.

```sh
python3 benchmarks/java/sections.py --offline --focused \
  --jar "$candidate" --previous "$baseline" \
  --out target/section-focused --forks 6 --warmup .18 --seconds .22
```

A sample is one full read, including all 4,096 cells for a section. The point case times batches of 256 fills and divides by the count. These are Java helper costs. They exclude command parsing, Rust, world mutation and gameplay.

The six focused forks also passed both required tests. Fifteen of 90 timed rows overlapped a disk burst. The predeclared guard rejected the entire timing set despite 3.05% average disk activity and 0.06% cgroup I/O stalls. Keep the single-entry reader and the ordinary loaded-section guard in production pending a clean experiment. No comparison in this section establishes faster reads, faster WorldEdit commands or higher FPS.

The development variant held the previous two block-state identities and IDs in local variables for one copy. On a change, it used the second ID when the current identity matched the second entry. Otherwise it called `Block.getId`. It then shifted the pair. A second change skipped the loaded-section branch for an exact four-byte output. Neither modification requires a different native library. The two proof JARs matched native bytes. The changes added 56 uncompressed bytes to `SectionRead.class`, 50 to `ServerCommands.class` and 77 to the fixture JAR.
