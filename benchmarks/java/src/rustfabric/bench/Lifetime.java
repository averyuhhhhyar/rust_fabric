package rustfabric.bench;

import dev.rustfabric.usage.InventoryChecks;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.management.BufferPoolMXBean;
import java.lang.management.ManagementFactory;
import java.lang.ref.WeakReference;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.ItemStack;

/** A dependency-free retention diagnostic. No native library is loaded by the child class loaders. */
public final class Lifetime {
    private static final String BRIDGE = "dev.rustfabric.usage.NativeBridge$Snapshots";

    private static Inventory inventory(String label) {
        return new Inventory(new ItemStack[] {
            new ItemStack(true), new ItemStack(false, 4, () -> label),
        });
    }

    // Run this on the same long-lived platform thread to expose retention by a
    // scratch ThreadLocal. Only the independent byte array may outlive the call.
    private static byte[] visit(URL jar, List<WeakReference<?>> references, int index) throws Throwable {
        try (var loader = new URLClassLoader(new URL[] {jar}, Lifetime.class.getClassLoader())) {
            Class<?> snapshots = Class.forName(BRIDGE, true, loader);
            if (snapshots.getClassLoader() != loader) throw new AssertionError("Shadowed input JAR");
            var stacks = MethodHandles.privateLookupIn(snapshots, MethodHandles.lookup())
                .findStatic(snapshots, "stacks", MethodType.methodType(byte[].class, Object.class));
            var scratch = snapshots.getDeclaredField("SCRATCH");
            if (!scratch.trySetAccessible()) throw new AssertionError("Missing scratch state");
            var slot = (ThreadLocal<?>) scratch.get(null);
            var big = inventory("x".repeat(1 << 20));
            var small = inventory("Tool 🪓 " + index);
            references.add(new WeakReference<>(loader));
            references.add(new WeakReference<>(small));
            references.add(new WeakReference<>(big));
            references.add(new WeakReference<>(big.getItem(1)));
            var original = (byte[]) stacks.invokeExact((Object) small);
            var outlier = (byte[]) stacks.invokeExact((Object) big);
            if (outlier.length < 1 << 20 || slot.get() != null)
                throw new AssertionError("Retained large scratch");
            var result = (byte[]) stacks.invokeExact((Object) small);
            if (result == original || !Arrays.equals(original, result)
                    || !Arrays.equals(InventoryChecks.reference(small), result))
                throw new AssertionError("Aliased or corrupt snapshot");
            if (!(slot.get() instanceof byte[] bytes) || bytes.length > 8192)
                throw new AssertionError("Unbounded scratch");
            return result;
        }
    }

    private static int uncollected(List<WeakReference<?>> references) throws InterruptedException {
        int retained = references.size();
        for (int attempt = 0; attempt < 10; ++attempt) {
            System.gc();
            Thread.sleep(20);
            retained = 0;
            for (var reference : references)
                if (!reference.refersTo(null)) ++retained;
            if (retained == 0) break;
        }
        return retained;
    }

    private static long processBytes(List<String> status, String field) {
        for (String line : status) {
            if (line.startsWith(field)) {
                String[] parts = line.split("\\s+");
                if (parts.length == 3 && parts[2].equals("kB"))
                    return 1024L * Long.parseLong(parts[1]);
            }
        }
        return -1;
    }

    private static void sample(int cycle, int retained, long output) throws java.io.IOException {
        // TODO: Linux exposes resident and peak bytes through procfs. Add working-set
        // counters on Windows and resident-size counters on macOS before comparing hosts.
        Path proc = Path.of("/proc/self/status");
        List<String> status = Files.isReadable(proc) ? Files.readAllLines(proc) : List.of();
        var classes = ManagementFactory.getClassLoadingMXBean();
        var memory = ManagementFactory.getMemoryMXBean();
        long direct = -1;
        for (var buffer : ManagementFactory.getPlatformMXBeans(BufferPoolMXBean.class))
            if (buffer.getName().equals("direct")) direct = buffer.getMemoryUsed();
        long collections = 0, millis = 0;
        for (var gc : ManagementFactory.getGarbageCollectorMXBeans()) {
            collections += gc.getCollectionCount();
            millis += gc.getCollectionTime();
        }
        System.out.println("RETAIN " + cycle + " " + retained + " " + classes.getLoadedClassCount()
            + " " + classes.getUnloadedClassCount() + " " + memory.getHeapMemoryUsage().getUsed()
            + " " + memory.getNonHeapMemoryUsage().getUsed() + " " + direct + " " + collections
            + " " + millis + " " + output + " " + processBytes(status, "VmRSS:")
            + " " + processBytes(status, "VmHWM:"));
    }

    public static void main(String[] args) throws Throwable {
        var jar = Path.of(args[0]).toUri().toURL();
        int cycles = Integer.parseInt(args[1]);
        int width = Integer.parseInt(args[2]);
        var outputs = new byte[width][];
        for (int cycle = 0; cycle < cycles; ++cycle) {
            var references = new ArrayList<WeakReference<?>>();
            for (int i = 0; i < width; ++i) outputs[i] = visit(jar, references, i);
            int retained = uncollected(references);
            long bytes = 0;
            for (int i = 0; i < width; ++i) {
                byte[] verify = InventoryChecks.reference(inventory("Tool 🪓 " + i));
                if (!Arrays.equals(verify, outputs[i])) throw new AssertionError("Changed retained bytes");
                bytes += outputs[i].length;
            }
            sample(cycle, retained, bytes);
            if (retained != 0) throw new AssertionError("Unresolved references after repeated collections");
        }
    }
}
