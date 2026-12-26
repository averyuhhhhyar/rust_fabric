# Bulk transfers through Project Panama

Use `#[fabric::java_export]` when a generated hook or an adapter needs to call Rust from Java. The default ABI is JNI. Choose `abi = "panama"` for a method with only primitive parameters, numeric slices and a primitive or unit return. The managed JDK compiles the adapter. Minecraft keeps the original Fabric listener, render thread and active class loader.

```rust
#[fabric::java_export(class = "org.example.Mesh", abi = "panama", segments = "copy")]
fn copy(src: &[u8], dst: &mut [u8], vertices: i32, stride: i32) -> bool {
    let (Ok(vertices), Ok(stride)) = (usize::try_from(vertices), usize::try_from(stride)) else {
        return false;
    };
    let Some(n) = vertices.checked_mul(stride) else { return false };
    let (Some(from), Some(to)) = (src.get(..n), dst.get_mut(..n)) else { return false };
    to.copy_from_slice(from);
    true
}
```

Two Java forms are generated here. The array form works when an ordinary Java array already holds the data. The optional segment form suits reusable native buffers. The compiler verifies Java descriptors, including both overloads in the final JAR, and records writable argument indices in `.bindings.json`. Give `segments` a distinct Java name if two array overloads would have the same segment signature.

```java
import java.lang.foreign.Arena;
import org.example.Mesh;

try (var arena = Arena.ofConfined()) {
    var source = arena.allocate(4096, 64);
    var destination = arena.allocate(4096, 64);
    // Fill source and reuse both segments for multiple calls on this thread.
    if (!Mesh.copy(source.asReadOnly(), destination, 256, 16)) {
        throw new IllegalArgumentException("Invalid vertex range");
    }
}
```

## Ownership and layout

| Rust | Java array | Segment layout |
| --- | --- | --- |
| `i8`, `u8` | `byte[]` | `JAVA_BYTE` |
| `i16` | `short[]` | `JAVA_SHORT` |
| `u16` | `char[]` | `JAVA_CHAR` |
| `i32` | `int[]` | `JAVA_INT` |
| `i64` | `long[]` | `JAVA_LONG` |
| `f32` | `float[]` | `JAVA_FLOAT` |
| `f64` | `double[]` | `JAVA_DOUBLE` |

- Supply initialized memory allocated by [Arena.ofConfined](https://docs.oracle.com/en/java/javase/25/docs/api/java.base/java/lang/foreign/Arena.html). The direct adapter rejects heap, mapped, closed, wrong-thread and shared nonempty segments. Do not pass a manufactured address, reinterpret memory or make a second alias to the allocation outside its arena.
- Segment size and start must meet the element layout. A slice contains at most `Integer.MAX_VALUE` elements. `MemorySegment.NULL` represents zero elements. Java `null` is invalid. Use `asSlice` to describe the actual range when a buffer has spare capacity.
- Typed numeric slices are native endian. Use `&[u8]` and explicit byte conversion for unaligned records, opaque data or network-order payloads.
- Multiple reads may overlap. A writable region is exclusive, including nested calls in the same mod. Never reenter another mod with a borrowed writable buffer or access its memory concurrently. The direct path rejects overlapping writers before creating Rust slices. Copying arrays reject repeated mutable arguments referencing the same nonempty array.
- Rust borrows last for this call only. Omit explicit lifetimes on slice arguments. Use owned data for deferred work. All Java memory operations remain on the caller's thread.
- The array path uses a private native copy and copies mutable results back on success. Direct segment writes are immediately visible and may be partial if the callback fails. A Rust panic becomes a Java exception. A primitive return reserves a separate result slot to keep errors distinct from valid values. A direct void method needs no per-call arena.

## Selecting a path

Prefer the ordinary event API and small direct primitive fields for simple notifications. Consider a segment overload if the producer already writes native memory or if reuse across large batches offsets validation costs. Compare the complete producer, transfer and consumer before choosing. Copying an existing array to a new segment manually for every event usually removes the reason to request a direct overload.

Run `cargo test -p cargo-fabric checked_hooks -- --ignored --nocapture` to validate JVM interoperability and `cargo test -p fabric-runtime segments` to exercise bounds, aliasing, nested calls and unwind cleanup. The [fixture](../tests/fixtures/hooks/Segments.java) includes checks for disjoint regions in one allocation, opposite-endian bytes and failed conversions.
