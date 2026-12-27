# Dedicated natural spawn control

Run this extra fixture in its own disposable server. It seeds the test level's random stream to replay a specific weighted draw. Keep the default lifecycle GameTests and any persistent game world separate.

Use a temporary copy of the framework checkout at the same revision as the packaged lifecycle JAR. In that copy only, add this table to `tests/fixtures/lifecycle/Cargo.toml` and leave the ordinary GameTest sources intact.

```toml
[package.metadata.fabric]
gametests = "natural/gametests"
```

Run from the copy's root with an absolute path to the matching JAR and a new empty, absolute test directory. For example, on Linux with `LIFECYCLE_JAR` already set, use

```sh
export RUST_FABRIC_TEST_ROOT="$(mktemp -d)"
cargo fabric test -p lifecycle-fixture --jar "$LIFECYCLE_JAR" --server
```

Expect one passing `NaturalSpawnTest.weightedGlider`. The control uses the loaded plains spawn pool, an in-memory player and a high empty column in the test chunk. It calls vanilla `NaturalSpawner.spawnCategoryForPosition` twice. The same draw must fail over stone and succeed over dirt. Vanilla inserts the mob. The test checks its registry identity, coordinates and Rust initialization data, then restores the column and disconnects the player.

This directly exercises the position routine. It does not measure ambient spawn rates or the frequency of natural ticks. Retain the test report, then discard the disposable copy and test world.
