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
