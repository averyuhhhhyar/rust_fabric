# Four-vertex packets

The optional `vertices` feature adds a development-only interop harness. No renderer runs in this comparison. Each input starts with a column-major 4 × 4 matrix. Every quad has a tint, packed light levels, two texture offsets and four interleaved vertices. The output drops the headers, transforms positions, multiplies color channels, scales texture coordinates and combines sky and block light independently. Unused words retain their original bits. Copy controls leave all vertex words intact.

```sh
cargo fabric --offline native -p interop-fixture -F vertices --out target/vertex-native
python3 benchmarks/java/run.py --offline --group math --profile gc --forks 1 \
  --source benchmarks/java/src/rustfabric/bench/Vertices.java \
  --main rustfabric.bench.Vertices --jvm-arg=-Xcheck:jni --jvm-arg=-Djoml.useMathFma=true \
  --library target/vertex-native/linux-x86_64.bin --out target/vertex-check \
  -- heap transform 36 1 32 256
```

Use the image for the current host. Repeat with `-Djoml.useMathFma=false`, a new output directory, and the desired arguments after `--`.

| Argument | Meaning |
| --- | --- |
| `heap` or `native` | Source words live in a Java array or in confined native memory. Both paths write a native destination. |
| `transform` or `copy` | Apply the synthetic transform or copy the four records in each packet. |
| Stride | Bytes per vertex, a multiple of four from 32 to 128. |
| Counts | One or more batch sizes of 1 to 256 quads. |

For heap sources compare Java, JNI array elements, JNI regions and a staged FFM downcall. Native sources compare direct Java segment reads and an ordinary FFM downcall. Transform variants also exercise JOML and Rust's `glam::Vec4`. Java and Rust share a fresh seed for each variant. Source changes and staging copies are included in the timed work. For timing remove both diagnostic options and use balanced fork counts divisible by the number of variants. Twelve forks cover every mode.

The separate `verify` entry point runs without timers. Compile `Meter.java` and `Vertices.java` with the managed JDK and the `math` group, set the same native library property and run the class with the single argument `verify`. The Linux x86-64 checked JNI run covered all 25 strides, three input offsets, one and 256 quads, both storage kinds and operations under both FMA policies. Short diagnostic runs at 36 bytes produced 48 rows per policy. The dyadic test values are deliberately exact. This checks field order, payload bits and guard bytes. It cannot establish identical rounding for arbitrary transforms or renderer throughput.
