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
profile=server
if [ -n "${RUST_FABRIC_TEST_SERVER_CACHE:-}" ]; then profile=server-shared; fi
packs="$RUST_FABRIC_TEST_ROOT/lifecycle-fixture/$profile/world/datapacks"
mkdir -p "$packs"
cp -R tests/fixtures/lifecycle/natural/rf-priority "$packs/"
cargo fabric test -p lifecycle-fixture --jar "$LIFECYCLE_JAR" --server
```

Expect one passing `NaturalSpawnTest.weightedGlider`. The control uses the loaded plains spawn pool, an in-memory player and a high empty column in the test chunk. It calls vanilla `NaturalSpawner.spawnCategoryForPosition` twice. The same draw must fail over stone and succeed over dirt. Vanilla inserts the mob. The test checks its registry identity, coordinates and Rust initialization data, then restores the column and disconnects the player.

The same connected observer must unlock the tool recipe by receiving a gem, then lose the recipe on reset. The test also checks that the supplied world data pack overrides stonecutting. The winning resource must come from `file/rf-priority` and produce three gems. The ordinary lifecycle test expects the original result without the override. A second mod vetoes one block break. Further breaks test ordinary drops, Silk Touch and creative mode using the live game mode controller.

The observer also tests both alternatives for the collector advancement, the required permit, reward grants and revocation. After disconnect and biome restoration, the test reloads the selected server packs and checks conditions and the stonecutting override again.

The Rust server data subscription reads the full provider stack on startup
and after each silent reload. The winning speed is 8. A second reload disables
the priority pack and reveals an invalid lower file. The previous Rust value
and revision must remain published. Restoring the pack must publish a new
revision. The test observes all four states through the mod's reload probe rule.

The same reloads change the `flash` block tag. Check that Fabric updates
fire odds when a block joins or leaves the tag and keeps explicit block
odds for the shared member.

This directly exercises the position routine. It does not measure ambient spawn rates or the frequency of natural ticks. Retain the test report, then discard the disposable copy and test world.
