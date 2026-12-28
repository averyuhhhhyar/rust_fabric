# Temporary native data and buffers

Run from the repository root after priming the development dependency groups. These isolated processes never enter a Minecraft renderer.

```sh
python3 benchmarks/java/run.py --offline --group memory \
  --source benchmarks/java/src/rustfabric/bench/Buffers.java \
  --main rustfabric.bench.Buffers --profile gc --forks 1 \
  --out target/buffer-netty --jvm-arg=-Dio.netty.leakDetection.level=paranoid \
  -- netty 0 8 136 512 4096 65536 1048576
python3 benchmarks/java/run.py --offline --group lwjgl-linux-x86_64 \
  --source benchmarks/java/src/rustfabric/bench/NativeScratch.java \
  --main rustfabric.bench.NativeScratch --profile gc --forks 1 \
  --out target/buffer-scratch -- 64 136 144 224 4096
```

Use the matching `lwjgl-<platform>` group on another target. The first experiment also supports `jdk` and `agrona` in place of `netty`. The common work copies through reusable intermediate storage to a result array. It covers payloads through 64 MiB. Every alternative first verifies both guard ranges and all output bytes. Every variant also verifies the previous timed output before resetting inputs. This measures staging costs and excludes native computation. The [separate JNI and FFM controls](transfers.md) include native transitions.

| Candidate | Java 25 diagnostic | Decision |
| --- | --- | --- |
| JDK | 42 checked rows over seven sizes, including empty | Keep byte arrays for independent owned results and explicit segments for scoped native buffers |
| Netty | 42 checked rows, pooled and unpooled heap, direct and composite ownership, paranoid leak detection | Keep in network code with explicit refcounts. No extra reference-counting layer in ordinary snapshots |
| Agrona 2.7.2 | Default run stops at `org.agrona.UnsafeApi` accessing unexported `jdk.internal.misc.Unsafe`. A diagnostic export allowed all 42 rows to complete | Reject a production dependency requiring a private JDK export. Do not require that export for game launches |
| Minecraft LWJGL | 60 checked scratch rows. Its legacy memory backend triggered Java 25's warning about `sun.misc.Unsafe` | No new LWJGL memory utility calls in the Panama rendering path |

The scratch cases preserve raw word bits, including a noncanonical NaN and signed zero, and compare newly created and reused storage separately. Native buffers must be four-byte aligned. Each temporary stack frame closes before the next operation. Native allocations made by LWJGL are explicitly freed. A direct JDK buffer follows its own cleanup policy. Java heap buffers need no physical-address assumption. The Netty owner releases every retained reference and checks component counts after releasing the composite.

For reproducible timing remove diagnostic flags and use `--balanced --forks 6` or a whole multiple. A successful short diagnostic does not prove a particular throughput advantage or rule out retention over a long game session. No CPU staging result here measures GPU work or a Vulkan submission.

## PLAY payload ownership

A codec reads a complete payload into a Java array before releasing the
network buffer. The [receive helper](../../crates/fabric/src/server/play.rs)
checks the channel limit before copying. Server and client receivers use a
local buffer for at most 256 bytes and an owned vector for larger inputs.
No JNI array stays pinned while a receiver sends a reply or calls Java.
An empty payload takes the same callback path with an empty slice.

A Linux x86-64 checked JNI probe compared the previous array conversion
with the helper on 16 sizes from zero through 1 MiB. It counted Rust heap
bytes requested **from before the input checks to entry into the receiver**.
The copying control requested the payload size. The helper requested zero
through 256 bytes, then the payload size. Java allocations, networking,
receiver work and elapsed time are outside this result. A nested callback
overwrote the Java array and received a second packet. The outer view kept
its original bytes, a thrown Java exception retained its identity and the
next call succeeded.

Run the release checks through the workspace scheduler where available.
Reserve the shared client slot through process exit. Change the path if
Cargo redirects the target directory.

```sh
cargo fabric build -p play-fixture --target linux-x86_64
cargo fabric test -p play-fixture --jar target/fabric/play-fixture-0.1.0-linux-x86_64.jar --client --server
```

The [server fixture](../../tests/fixtures/play/gametests/java/dev/rustfabric/tests/PlayTest.java)
checks empty replies and sizes 1, 255, 256 and 257, plus rejection of 258 bytes
on a channel bounded at 257. The [client fixture](../../tests/fixtures/play/src/mirror.rs)
receives 257 and 256 bytes on both sides of a world reopen. Require both
suites to succeed and the marker `RUST_FABRIC_CLIENT_PLAY_OK`. The buffer
benchmark above exercises network storage separately.

### Selection updates

WorldEdit's [CUI producer](../../examples/worldedit/src/regions/cui.rs) checks
the 1,024-message cap before emitting a reset. It reuses one string per
update and keeps each UTF-8 payload distinct on the wire. The first failed
send stops formatting. Per-packet checks still detect a replacement connection.
Run `cargo test -p worldedit regions::cui` to check ordering, output reuse,
rejection of oversized updates and a refused second message. For a live
comparison use the same negotiated protocol and compare recipient, channel
and raw payload bytes in order, including a reconnect.
