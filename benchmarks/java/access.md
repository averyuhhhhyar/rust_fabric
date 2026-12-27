# Java method, field and JNI access

The access harness resolves actual generated JVM member names and descriptors from a portable hooks-fixture release receipt. It rejects edited packages or a mismatch between the generated fields and method descriptors. On the single owner thread it checks the checksum and every final field value for each alternative on an odd-length trace before timing. Access initialization and method resolution occur outside the timed loops.

```sh
cargo fabric --offline build -p hooks-fixture --target linux-x86_64
cargo fabric --offline native -p interop-fixture -F bench --out target/access-interop
python3 benchmarks/java/access.py --offline --profile gc --forks 1 \
  --jar target/fabric/hooks-fixture-0.1.0-linux-x86_64.jar \
  --library target/access-interop/linux-x86_64.bin --out target/access-diagnostic
```

Use the matching host paths. The optional native library enables two additional round-trip controls built with the same cached jni-rs bindings used for ordinary Java fields and virtual methods. A field trial enters Rust once, sets one point and reads another through cached JNI IDs, then returns to Java. A virtual-method trial calls the Java method from one JNI entry. The packaged alternatives call the generated Java adapter directly through a stable typed method handle. These microbenchmarks isolate the in-process adapter cost from event selection and JNI object transport in a mod.

For timing, omit the diagnostic mode and pass `--forks 6` or a multiple of six. Keep inlining logs in a separate `--profile jit` output folder. The caller owns all Java point objects and methods. Do not mistake the single-writer CAS and fetch-add results for a contention test. The Java publication stress tests exercise actual simultaneous readers and writers.

## Required visibility

The generated reflection holder publishes a resolved handle once per mod class loader. Reads and writes use volatile access even if the declaring field lacks a volatile modifier. The source descriptor alone cannot establish that sharing is absent or that weaker ordering is safe. The plain, opaque and release/acquire groups operate on a private model in one thread. Those controls leave production access ordering unchanged. The hot path performs no reflective discovery.
