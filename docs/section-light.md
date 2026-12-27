# Optional section light planes

## Subscribe from a client initializer

Install one stream per mod from `ClientModInitializer::on_initialize_client`. Choose `fabric::client::sections::Stream` for nonempty sections containing only mapped block states. Choose `LitStream` to receive both light planes alongside the states, including loaded air sections and updates that change only lighting.

```rust
use fabric::client::sections::{Change, LitSection, LitStream};

fn install() {
    LitStream {
        radius: 1,
        per_tick: 8,
        map: |state| state.state_id as u32,
        changed: |change| {
            if let Change::Replace(at, LitSection { cells, lighting }) = change {
                let i = 3 | (7 << 4) | (12 << 8);
                println!("{at:?} state {} block light {:?}", cells[i], lighting.block.get(i));
            }
        },
    }
    .install();
}
```

The cube follows the camera. A radius of 1 covers up to 27 loaded sections. The closest dirty sections are sent first, at most eight replacements per tick in this example. The producer never requests a chunk load. A batch can span several ticks. Treat `Change::Reset` as a new world generation and clear cached cells, in-flight results and state mappings. Remove a section on `Change::Remove`. When processing snapshots on workers, validate the world generation and the section revision before applying results.

The game thread maps each observed block state once per world. Raw state IDs are local to that runtime. `has_block_entity` indicates that the state supports a block entity. The actual entity data remains in Minecraft. Each changed batch crosses into Rust once through Panama. Callbacks run synchronously with owned cells and light planes. Keep expensive processing off the game thread.

`client.light` selects the stream, light reader and update mixin together. The plain stream omits the mixin and light engine reads. The generated Java helper `SectionRead.light(DataLayer, MemorySegment, long)` reads one stable Minecraft 26.4.1 light plane. Its binding key is `section.light`, with `section.read` as its only dependency.

## Reading one plane

Call on the owner thread using the layer belonging to the current section. Supply separate tags and nonoverlapping output ranges if both planes are requested. The offset is in **bytes**. The return value determines which bytes are valid.

| Tag | Meaning | Bytes written |
| ---: | --- | ---: |
| `-1` (`LIGHT_ABSENT`) | No layer is available | 0 |
| `0` through `15` | Every cell has this light level | 0 |
| `16` (`LIGHT_DENSE`) | One packed section | 2,048 |

The zero-byte paths leave old destination contents untouched. They never validate or dereference the segment or offset. Consumers must use the tag and ignore stale bytes. Keep the dimension's sky-light capability separate from an absent sky plane. An unavailable plane cannot establish that a section is dark.

The dense path requires 2,048 writable bytes in an accessible and live segment. The operation copies into caller-owned storage and keeps no references to the source or output. A negative offset, insufficient capacity, a read-only segment, a closed arena or the wrong thread fails before publication. Discard a partial multi-plane frame on failure.

For local coordinates in `0..16`, use `i = x | (z << 4) | (y << 8)`. Byte `offset + (i >> 1)` stores the even cell in the low nibble and the odd cell in the high nibble. There is no host-dependent word order or padding. Both materialized constant layers and lazy defaults return a constant tag. Reading a lazy default keeps it unmaterialized.

## Trace light through leaf cutouts

Call `Stream::install_with_leaf_coverage` to supply a second mapper of type
`fn(BlockInfo<'_>, LeafCoverage<'_>) -> u32`. A supported leaf state goes
through this mapper once per palette. The regular mapper handles other
states, including unsupported models. Ordinary and lit streams skip model
lookups. No additional per-cell payload is needed.

The client thread reads the active single-variant model and requires six
full 16 × 16 cutout faces. Animated, translucent and missing textures are
unsupported. A resource invalidation or model set replacement resets the
palette. Clear any saved indices on `Change::Reset`. Only keep owned masks
on workers.

`LeafCoverage::faces()` returns six arrays of eight words, ordered −X, +X,
−Y, +Y, −Z, +Z. For an axis numbered 0, 1 or 2, columns increase along
`(axis + 1) % 3` and rows along `(axis + 2) % 3`. An opaque texel sets bit
`(column + 16 * row) % 32` in word `row / 2`. The wire uses option bit 17,
palette flag 8 and 192 bytes of big-endian words following the state name.
A separate water height can accompany coverage.

## Read the neighbors of one section

Use this path for a renderer that already knows which section to rebuild. The
block stream is cheaper in data volume if you only need changed block states.
Calling `fabric::client::sections::Neighborhood::decode` selects the
`client.neighborhood` helper, the light and clipping readers and the invalidation
mixins. This selection does not start a section stream.

Expose a synchronous Panama receiver in the mod. A minimal receiver can count
the known cells, including air.

```rust
use fabric::client::sections::Neighborhood;

#[fabric::java_export(class = "dev.example.Terrain", abi = "panama", segments = "count")]
fn count(frame: &[i32]) -> i32 {
    let Some(view) = Neighborhood::decode(frame) else {
        return -1;
    };
    view.states().iter().filter(|&&id| id >= 0).count() as i32
}
```

On the client thread, keep a `SectionNeighborhood` instance from the generated
mod package in a try-with-resources scope. Reuse it across captures and close
it on that thread at shutdown. Pass **section coordinates** to
`reader.capture(client, x, y, z, frame -> ...)`. In the callback,
`dev.example.Terrain.count(frame)` accepts the read-only `MemorySegment`
directly. This call is synchronous and the segment expires when the callback
returns. Only send the decoded Rust values to a worker.

The snapshot contains 8,000 state IDs. Local coordinates range from −2
through 17 on each axis, including edges and corners. X varies fastest,
followed by Z and Y. `state([x, y, z])` returns `None` for a missing cell.
`section([dx, dy, dz])` accepts offsets from −1 through 1 and distinguishes
unloaded neighbors, out-of-height sections, loaded air and populated sections.
Each loaded section includes 64 biome IDs in the same axis order. Light can
extend beyond build height. Keep all numeric IDs within the captured world.

A null ticket means the capture was unavailable or invalidated while reading.
Keep each non-null ticket on the client thread. On completion call
`ticket.publishIfCurrent(action)` there exactly once. A false return discards
stale work. Close the ticket on cancellation or failure. Changes to any of the
27 section coordinates, world replacement and resource reloads invalidate
the relevant tickets. Call `SectionNeighborhood.invalidate` for extra
renderer-specific changes. The [live fixture](../tests/fixtures/lifecycle/gametests/java/dev/rustfabric/tests/NeighborhoodChecks.java)
shows the capture, publication and stale-result checks.

## Ownership and verification

Only a consumer that copies the bytes into owned data can retain them after the backing arena expires. Neither workers nor later frames may retain live world objects. Include light-only updates in dirtiness tracking, and invalidate old results when a section, dimension or world changes. Consumers that need to preserve Java object identity should continue using their existing owner-thread layer reference.

Run `cargo test -p cargo-fabric checked_sections -- --ignored --nocapture` with the managed JDK. The harness compiles all seven combinations of clipping, packed states and lighting. It checks the light path against the game’s actual `DataLayer` and compares every decoded cell, including negative and unaligned destination offsets, stale bytes and the two-plane boundary. No Minecraft world is needed for this helper check.

The same `checked_sections` test compiles the leaf reader against the game
API. A synthetic cutout verifies rotations, mirrored faces, unsupported
models and resource invalidation using the game's UV codec.

Run `cargo test -p cargo-fabric checked_neighborhood_adapters -- --ignored` with cached managed dependencies. It compiles the neighborhood-only adapters, checks the provided Netty classes and verifies the stream was omitted.

Run `cargo fabric test -p lifecycle-fixture --client --server` for a host-only game check. The client compares a digest of all 4,096 mapped states and both light planes with Java reads. It also checks the 20³ block neighborhood, biome IDs and light planes of the 27 sections. A light notification without a block change must invalidate the pending result and refresh the stream. Look for both `RUST_FABRIC_LIT_SECTION_CHECKED` and `RUST_FABRIC_NEIGHBORHOOD_CHECKED` in the client log.
