# Exporting generated server data

Declare resources in reachable code and request the Fabric data generator
from common initialization. This example creates an item tag without
registering a custom item.

```rust
use fabric::content::{DataGenerator, item_tag};
use fabric::prelude::*;

#[fabric::init(id = "amber")]
pub struct Amber;

impl ModInitializer for Amber {
    fn on_initialize() {
        DataGenerator::server_pack();
        item_tag!("amber:materials", values = ["minecraft:amethyst_shard"]);
    }
}
```

Run `cargo fabric datagen` in the mod crate. Use `-p` to select a workspace
member or `--jar` to verify and export an existing host-compatible build.
Without `--jar` the CLI builds for the host in debug mode. It uses the managed
JDK and Gradle and launches Fabric's dedicated data generator. No player or
ordinary server is started.

The CLI prints a fresh output path below the project's Fabric target directory.
Read `data/amber/tags/item/materials.json` relative to this path. Keep your
source tree separate. Minecraft can remove stale files in its generator
directory. Clean up previous exports when they are no longer needed.

The entrypoint exports the exact server JSON the Rust packager selected,
including recipes, tags, advancements and world generation declarations.
Mining tags may use the `minecraft` namespace. The provider reads files from
its own mod container. It excludes manually supplied resources and client
assets and requires at least one generated server file. The output is a
resource tree. Supply your own pack metadata when distributing it separately.

Ordinary packaging already includes these resources and requires no
generation run. This opt-in provider does not implement arbitrary Java
generators or build registries. If you also declare a Java data generator,
assign different output paths. The CLI keeps the generated `data/` tree and
discards the temporary generator cache and unrelated files. It checks every
selected Rust file against its packaged digest. A changed or missing file fails the export.

For offline use, populate the managed dependencies first. The isolated
offline profile requires the existing Linux shared server test cache via
`RUST_FABRIC_TEST_SERVER_CACHE`. Other systems can use online preparation.

## Checking the CLI with existing builds

Run this check from the framework workspace root with a CLI and two
host-compatible fixture JARs from the same revision. Use a single dedicated
server reservation on a shared host. Add `--offline` with a prepared cache.

```sh
python3 scripts/test-datagen.py "$CARGO_FABRIC" "$HELLO_WORLD_JAR" "$LIFECYCLE_JAR"
```

The check first verifies that HelloWorld has no provider. It then exports
the lifecycle fixture twice under a disposable Cargo target, checks every
generated file against the packaged digest and confirms that the second run
leaves the first export intact. The export contains both enabled and
suppressed resources. The lifecycle GameTest checks which recipes,
advancements and loot tables the game actually loads.
