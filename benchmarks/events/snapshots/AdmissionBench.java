package rustfabric.bench;

import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.util.SplittableRandom;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents.ClientStopping;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.EndTick;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import rustfabric.bench.Meter.Variant;
import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents.CLIENT_STOPPING;
import static net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.END_CLIENT_TICK;

/** Same occupied Tokio listener in two real libraries. Only admission differs. */
public final class AdmissionBench {
    private static final int BATCH = 1000;

    private static URLClassLoader open(String jar) throws Exception {
        URL location = Path.of(jar).toRealPath().toUri().toURL();
        return new URLClassLoader(new URL[]{location}, AdmissionBench.class.getClassLoader());
    }

    private static final class Trial {
        private final boolean gated;
        private final EndTick tick;
        private final ClientStopping stop;
        private final MethodHandle count;
        private final Minecraft client = new Minecraft();
        private final LocalPlayer actor = new LocalPlayer(1);

        private Trial(ClassLoader loader, boolean gated) throws Throwable {
            this.gated = gated;
            Class<?> entry = Class.forName("dev.rustfabric.samples.SamplesClient", true, loader);
            Class<?> trace = Class.forName("dev.rustfabric.samples.Trace", false, loader);
            if (entry.getClassLoader() != loader || trace.getClassLoader() != loader) {
                throw new AssertionError("Mod leaked onto classpath");
            }
            var mod = (ClientModInitializer) entry.getConstructor().newInstance();
            mod.onInitializeClient();
            tick = END_CLIENT_TICK.detachForComparison();
            stop = CLIENT_STOPPING.detachForComparison();
            count = MethodHandles.publicLookup().findStatic(trace, "total",
                MethodType.methodType(long.class, int.class));
            client.player = actor;
            tick.onEndTick(client);
            await(0, 1);
            if (actor.inventories != 1 || actor.inventory.stack.counts != 1) {
                throw new AssertionError("The first input was not captured exactly once");
            }
        }

        private void await(int slot, long expected) throws Throwable {
            long deadline = System.nanoTime() + 5_000_000_000L;
            while ((long) count.invokeExact(slot) != expected) {
                if (System.nanoTime() - deadline >= 0) throw new AssertionError("Listener deadline");
                Thread.sleep(1L);
            }
        }

        private Variant trial(boolean[] inputs, int matches) {
            return new Variant(gated ? "early" : "rust", operations -> {
                if (operations != BATCH) throw new AssertionError("Unexpected batch size");
                int inventories = actor.inventories;
                int fields = actor.inventory.stack.counts;
                for (int i = 0; i < operations; ++i) {
                    client.player = inputs[i] ? actor : null;
                    tick.onEndTick(client);
                }
                // Validate every measured batch, including JIT-compiled runs.
                int reads = gated ? 0 : matches;
                if (actor.inventories - inventories != reads
                        || actor.inventory.stack.counts - fields != reads) {
                    throw new AssertionError("Unexpected transfer count");
                }
                long delivered = (long) count.invokeExact(0);
                if (delivered != 1) throw new AssertionError("Another future started");
                return delivered;
            });
        }

        private void finish() throws Throwable {
            stop.onClientStopping(client);
            await(1, 1);
            if ((long) count.invokeExact(0) != 1) throw new AssertionError("Late work");
        }
    }

    public static void main(String[] args) throws Throwable {
        try (var baseline = open(args[0]); var candidate = open(args[1])) {
            var rust = new Trial(baseline, false);
            var early = new Trial(candidate, true);
            var random = new SplittableRandom(26_04_01L);
            for (int rate : new int[]{0, 1, 10, 50, 100}) {
                int matches = BATCH * rate / 100;
                boolean[] inputs = new boolean[BATCH];
                for (int i = 0; i < matches; ++i) inputs[i] = true;
                for (int i = BATCH - 1; i > 0; --i) {
                    int other = random.nextInt(i + 1);
                    boolean value = inputs[other];
                    inputs[other] = inputs[i];
                    inputs[i] = value;
                }
                var ordinary = rust.trial(inputs, matches);
                var guarded = early.trial(inputs, matches);
                if (Boolean.getBoolean("admission.check")) {
                    if (ordinary.work().batch(BATCH) != guarded.work().batch(BATCH)) {
                        throw new AssertionError("Different listener state");
                    }
                    System.out.println("ADMISSION_CHECK matches=" + matches);
                } else {
                    Meter.compare("pending-" + rate, BATCH, ordinary, guarded);
                }
            }
            rust.finish();
            early.finish();
            System.out.println("ADMISSION_BOTH_STOPPED");
        }
    }
}
