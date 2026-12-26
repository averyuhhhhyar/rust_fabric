# Optional section light planes

`SectionRead.light(DataLayer, MemorySegment, long)` reads a single, stable Minecraft 26.4.1 light plane. It is a Java helper for generated adapters. The binding plan includes it through `section.light`, with `section.read` as its only dependency. A normal clipped state read and a state stream omit the light code. Consumers select block and sky light independently and skip unrequested lookups entirely.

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
