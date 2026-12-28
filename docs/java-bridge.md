# Where the generated Java runs

A mod registers its behavior in Rust. The packager uses the linked binding
selection to generate classes that implement Fabric and Minecraft contracts.
When adding an API, first decide which side owns the objects, the ordering
rules and the lifetime of the result.

| Work | Java responsibility | Rust responsibility |
| --- | --- | --- |
| Initialization and linkage | Extract the matching library, implement JVM entrypoints and attach Fabric listeners. Resolve Java members under the mod's class loader. | Infer implemented traits, validate descriptors, select dependencies and initialize mod state. |
| Events | Evaluate selected typed predicates on the game thread, apply eligibility and enter native dispatch once for the invocation when required. | Keep callback ordering and continuation semantics, own listener lists, isolate panics and schedule work that owns its inputs. See [event builders](event-builders.md). |
| Gameplay and registries | Ask the live registry for current IDs and use the game APIs that perform mutations, notifications and synchronization. | Declare content and lookup requirements, operate on owned snapshots and request game-thread writes. See [registry tables](registry-tables.md) and [bulk edits](transfers.md). |
| Section and model data | Read Minecraft's live section, model and sprite objects on their owner thread. Pack selected data during the callback. | Consume bounded batches. The raytrace example builds its geometry, acceleration structures and GPU work in its Rust modules. |
| Vulkan | Capture the current render target, camera and device handles through the generated hooks. Pass the frame packet through Panama. | Record commands within the frame lifetime and manage per-device allocations and disposal. See [Panama](panama.md). |
| Resource generation | Implement Fabric's data generator entrypoint and write through Minecraft's cached output during export. | Select resource declarations and generate server JSON while packaging. See [data generation](datagen.md). |

## Editing a template

Start in the packager's [bridge module](../crates/cargo-fabric/src/bridge.rs).
Its content, commands, sections and hooks modules select companion classes.
Inline fragments from `java/bridge/` may depend on fields or methods in the
outer class. Check the assembled source for the smallest consumer as well as
a consumer that combines related features. The template validator checks
unexpanded directives and substitution markers before compilation.
The managed compiler cache keys include source bytes, compiler arguments and
the ordered classpath. A Rust-only edit can still change the Java selection.

Give a new operation an explicit selection edge. A read-only transfer
should select only the read helpers its generated code calls. Test the empty,
read-only and mixed read/write cases. For any wire change, check the encoder
and decoder, lengths, byte order and fingerprint together. Use the packaged
`.sources.zip`, `.bindings.json` and the [test matrix](testing.md) to
inspect the consumer's actual output.

## Decisions that depend on measurements

The leaf-coverage adapter inspects Minecraft model variants, UVs and sprite
transparency to produce a small mask per supported state. Moving only the
per-pixel loop into Rust would require transferring the source alpha data
and orientation first. Compare that complete extraction and transfer with
the current mask path during model reload before changing ownership.
Similarly, keep NBT reads and writes that invoke Minecraft block-entity
serialization next to the game object. Measure the byte framing independently
from the serializer before introducing an extra crossing or buffer.
