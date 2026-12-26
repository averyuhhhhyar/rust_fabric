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

Volumes use fixed section-relative start coordinates and range in size from a single cell to 128 × 64 × 128. They include the cost of the loaded-chunk guard. The control warms the chunk cache before timing. Falling back from the candidate fails the trial. The palette cases use real Minecraft storage detached from world mutations, with uniform stone, uniform cave air, alternating layers and stripes, and sparse dirt. Raw palette reads preserve cave air. Loaded world reads follow the game's all-air behavior.

Both paths write the same confined native segment. The harness checks every output byte against the original before and after timing, and reads a changing output position in each invocation. It rotates order across even numbers of JVMs. The server runs one comparison per GameTest tick so each case finishes before proceeding to the next. See [the measurement guide](README.md#run-a-generated-adapter-or-a-game-fixture) for the report fields.

The reported times exclude command parsing, JNI, Rust processing, chunk loading, lighting and mutations. Use matched end-to-end workloads to assess their impact. The build and game launch overhead appears in the fork elapsed time only. Retain the JSONL, log and environment files with results.

## Qualification

A six-fork diagnostic on Temurin 25.0.5.1, Linux x86-64 and Minecraft 26.4.1 compared 12 pairs of paths per server. Both required GameTests passed in each server. Every inspected volume and palette matched. A workstation disk guard rejected this timing set. Fourteen of the 144 timed intervals overlapped periods exceeding its 15% one-second disk busy limit even though mean disk busy was 2.16%. The logs, worlds and measurement files used a RAM filesystem. The individual source of the physical I/O could not be isolated in this run. Retain the full set for diagnostics and run a separate clean comparison before making performance claims.

The diagnostics motivated checking two possible regressions. Single-block reads pay the loaded-section checks for just one value. Alternating blocks do not benefit from remembering only the previous state. Check those alongside homogeneous, layered and sparse sections to avoid tuning for a single distribution.
