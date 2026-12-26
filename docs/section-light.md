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

## Ownership and verification

Only a consumer that copies the bytes into owned data can retain them after the backing arena expires. Neither workers nor later frames may retain live world objects. Include light-only updates in dirtiness tracking, and invalidate old results when a section, dimension or world changes. Consumers that need to preserve Java object identity should continue using their existing owner-thread layer reference.

Run `cargo test -p cargo-fabric checked_sections -- --ignored --nocapture` with the managed JDK. The harness compiles all seven combinations of clipping, packed states and lighting. It checks the light path against the game’s actual `DataLayer` and compares every decoded cell, including negative and unaligned destination offsets, stale bytes and the two-plane boundary. No Minecraft world is needed for this helper check.

Run `cargo fabric test -p lifecycle-fixture --production --client --server` for a real world check. The client compares a digest of all 4,096 mapped states and both light planes with Java reads, sends a light notification without changing a block and requires a fresh matching snapshot. Look for `RUST_FABRIC_LIT_SECTION_CHECKED` in the client log.
