# Scoped server transfer diagnostics

The [transfer suite](transfers.md) measures repeated transfers with views created before the loop.
Here the scoped method opens and closes the server's actual TransferScope on every call.
The control keeps views of the same thread-confined storage for the trial. Its lifetime is
valid only because the fixture owns the buffers. Never retain a caller's views across game calls.

The runner extracts the nested class from java/bridge/ServerBlocks.java.in, records both
templates and the emitted Java in run.json, and uses the managed JDK with only the offline
jmh dependency group. Warm the pinned dependencies first. Choose a fresh output per command.

```sh
python3 benchmarks/java/jmh.py --offline --scopes --profile verify --out target/scope-check
python3 benchmarks/java/jmh.py --offline --scopes --size 4096 --access points --out target/scope-points
python3 benchmarks/java/jmh.py --offline --scopes --profile gc --size 4096 --access points --out target/scope-gc
python3 benchmarks/java/jmh.py --offline --scopes --profile jit --size 4096 --access points --methods scoped --forks 1 --out target/scope-jit
```

Verification skips the JMH timer. It checks every input and output word, guards, signed
overflow in the transform, invalid ranges and expiry. Both measured methods perform the
same synthetic transform with a changing seed. Setup exercises both routes, and teardown
checks final contents before releasing the arena. Each operation is one entire window.

| Access | Input per row | Output per row |
| --- | ---: | ---: |
| volume | 0 | 4 bytes |
| points | 12 bytes | 4 bytes |
| edits | 16 bytes | 4 bytes |

Sizes are 1, 17, 4096 and 65536 rows. A 4096-row point window reads 49152 bytes and
writes 16384. Results cover binding, validation, access and scope close on one thread.
They exclude JNI transition, Minecraft work and native allocation of the backing buffers.

GC uses normalized allocation bytes per window. The JIT profile accepts a single method,
shape, size and fork. Inspect run.log for PrintCompilation entries and tier changes.
Only uninstrumented timing runs qualify for latency comparisons. Use independent forks
and keep all diagnostics separate. A prebound advantage cannot justify extending a borrow.
