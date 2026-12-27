package dev.rustfabric.usage;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Random;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.ItemStack;

/** Byte-for-byte oracle for the generated display-only inventory snapshot. */
public final class InventoryChecks {
    private InventoryChecks() {}
    // Allow benchmark controls to use the reference encoder without loading a mod.
    private static final class Generated {
        private static final MethodHandle ENCODE;
        static {
            try {
                Class<?> bridge = Class.forName("dev.rustfabric.usage.NativeBridge");
                var lookup = MethodHandles.privateLookupIn(bridge, MethodHandles.lookup());
                ENCODE = lookup.findStatic(bridge, "stackData",
                    MethodType.methodType(byte[].class, Object.class));
            } catch (ReflectiveOperationException error) {
                throw new ExceptionInInitializerError(error);
            }
        }
    }

    private static int retained() throws ReflectiveOperationException {
        Class<?> codec = Class.forName("dev.rustfabric.usage.NativeBridge$Snapshots");
        var field = codec.getDeclaredField("SCRATCH");
        if (!field.trySetAccessible()) throw new AssertionError("Inaccessible scratch field");
        ThreadLocal<?> slot = (ThreadLocal<?>) field.get(null);
        byte[] bytes = (byte[]) slot.get();
        if (bytes == null) return 0;
        if (bytes.length > 8192) throw new AssertionError("Retained large scratch " + bytes.length);
        return bytes.length;
    }

    public static byte[] generated(Inventory inventory) {
        try {
            return (byte[]) Generated.ENCODE.invokeExact((Object) inventory);
        } catch (RuntimeException | Error ex) {
            throw ex;
        } catch (Throwable ex) {
            throw new AssertionError(ex);
        }
    }

    public static byte[] reference(Inventory inventory) throws IOException {
        var bytes = new ByteArrayOutputStream(512);
        try (var out = new DataOutputStream(bytes)) {
            int count = inventory.getContainerSize();
            out.writeInt(count);
            for (int i = 0; i < count; ++i) {
                ItemStack stack = inventory.getItem(i);
                boolean present = !stack.isEmpty();
                out.writeBoolean(present);
                if (present) {
                    out.writeInt(stack.getCount());
                    byte[] name = stack.getHoverName().getString().getBytes(StandardCharsets.UTF_8);
                    out.writeInt(name.length);
                    out.write(name);
                }
            }
        }
        return bytes.toByteArray();
    }

    private static ItemStack item(String name) {
        return new ItemStack(false, 1 + (name.hashCode() & 63), () -> name);
    }

    private static Inventory slots(ItemStack... items) { return new Inventory(items); }

    private static void verify(Inventory inventory) throws IOException {
        byte[] expected = reference(inventory);
        byte[] actual = generated(inventory);
        int where = Arrays.mismatch(expected, actual);
        if (where != -1) throw new AssertionError("Snapshot differs at byte " + where);
    }

    private static void strings(int seed) throws IOException {
        Random random = new Random(seed);
        for (int i = 0; i < 500; ++i) {
            char[] chars = new char[random.nextInt(1024)];
            for (int k = 0; k < chars.length; ++k) chars[k] = (char) random.nextInt(65536);
            verify(slots(item("a" + i), item(new String(chars)), item("🧊")));
        }
    }

    public static void main(String[] args) throws Exception {
        verify(slots());
        if (retained() == 0) throw new AssertionError("Small buffer was not reused");
        // Include every UTF-16 unit, separating surrogates with ASCII.
        char[] units = new char[64];
        for (int base = 0; base <= Character.MAX_VALUE; base += 32) {
            for (int i = 0; i < 32; i++) {
                units[2 * i] = 'x';
                units[2 * i + 1] = (char) (base + i);
            }
            verify(slots(item(new String(units))));
        }
        verify(slots(item("é雪\ud800"), item("雪💎"), item("é\udfff!"), item("after")));
        String prefix = "x".repeat(63);
        verify(slots(item(prefix), item(prefix + "\u007f"), item(prefix + "ab")));
        verify(slots(item(prefix + "\u0080"), item(prefix + "\ud800"), item("after")));
        // Fill the current scratch through the last byte of a second name.
        // Two present slots use a slot count, two flags and four integers.
        int room = retained() - (5 * Integer.BYTES + 2);
        verify(slots(item("y".repeat(room - 66)), item(prefix + "\u0800")));
        verify(slots(item("y".repeat(room - 65)), item(prefix + "\u07ff")));
        var leading = item("y".repeat(room - 64));
        verify(slots(leading, item(prefix + "\0")));
        verify(slots(leading, item(prefix + "\u0080"), item("after growth")));
        var empty = new ItemStack(true, 0, () -> { throw new AssertionError("Empty name read"); });
        var full = new ItemStack[4096];
        Arrays.fill(full, empty);
        verify(slots(full));
        Arrays.fill(full, item("雪⛄"));
        verify(slots(full));
        verify(slots(item(""), item("\0"), item("é"), item("∞"), item("😎"),
            item("\ud800"), item("\udfff"), item("\ud810\ud811\udc02")));
        verify(slots(item("x".repeat(2048))));
        int capacity = retained();
        verify(slots(item("small")));
        if (capacity < 2048 || retained() != capacity) throw new AssertionError("Lost bounded capacity");
        Inventory nested = slots(item("x".repeat(1 << 20)), item("💎"));
        byte[] expected = reference(nested);
        byte[] retained = generated(nested);
        if (!Arrays.equals(retained, expected)) throw new AssertionError("Large name mismatch");
        if (retained() != 0) throw new AssertionError("Outlier retained");
        var reentrant = new ItemStack(false, 17, () -> {
            if (!Arrays.equals(generated(nested), expected)) throw new AssertionError("Nested snapshot");
            return "outer";
        });
        verify(slots(item("before"), reentrant, item("after")));
        if (retained() == 0) throw new AssertionError("Lost outer scratch");

        var fault = new IllegalStateException("Component unavailable");
        try {
            generated(slots(item("before"), new ItemStack(false, 1, () -> { throw fault; })));
            throw new AssertionError("Suppressed name error");
        } catch (IllegalStateException actual) {
            if (actual != fault) throw actual;
        }
        if (retained() == 0) throw new AssertionError("Lost scratch on exception");
        verify(slots(item("after failure")));

        try (var workers = Executors.newFixedThreadPool(4)) {
            var results = new Future<?>[4];
            for (int i = 0; i < results.length; ++i) {
                final int seed = i + 95;
                results[i] = workers.submit(() -> {
                    strings(seed);
                    retained();
                    return null;
                });
            }
            for (var result : results) result.get();
        }
        if (!Arrays.equals(retained, expected)) throw new AssertionError("Previously returned bytes changed");
    }
}
