# Ambient creature spawning

Use a fresh, disposable dedicated GameTest server for this test alone. The test mod overrides the flat GameTest preset with two layers under an open plains surface. Once the in-memory player has loaded the area, the test creates an 8 × 8 checkerboard of grass and coarse dirt across the central 128 × 128 blocks. In 26.4.1 the glider requires the dirt tag and vanilla farm animals require grass, so both surfaces are necessary. The test leaves the registered mob weights, spawn rules and random streams in the game's hands.

In a temporary checkout matching the lifecycle JAR, add the following to `tests/fixtures/lifecycle/Cargo.toml`.

```toml
[package.metadata.fabric]
gametests = "ambient/gametests"
```

With `LIFECYCLE_JAR` set to the absolute path of that JAR, run from the temporary checkout root on Linux.

```sh
export RUST_FABRIC_TEST_ROOT="$(mktemp -d)"
cargo fabric test -p lifecycle-fixture --jar "$LIFECYCLE_JAR" --server
```

Expect one passing `AmbientSpawnTest.ambientGlider`. The observer checks a full passive spawning interval without a player and another with a connected player and mob spawning disabled. After enabling spawning, it observes entity loads originating in vanilla's server chunk tick, validates distance, biome and the Rust glider's ground, coordinate predicate and saved data, and requires a vanilla animal from the same population. It waits for a saturated creature cap to block a complete opportunity, clears observed births and requires another wave. The cap comes from the server's own counts, which exclude persistent gliders on later ticks.

Ticks and counts vary. The test allows 24,000 accelerated ticks and a 60-second wall-clock guard. It measures no spawn rate. Save the XML report and the `[ambient]` lines, then discard the disposable checkout and profile. Keep the separate `natural` fixture for its controlled weighted draw and position checks.
