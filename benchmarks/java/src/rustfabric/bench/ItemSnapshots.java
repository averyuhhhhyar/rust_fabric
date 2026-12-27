package rustfabric.bench;

import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Random;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;

/** Paired identity-only snapshots from the generated samples fixture. */
public final class ItemSnapshots {
    private static final String BRIDGE = "dev.rustfabric.samples.NativeBridge$";
    private static final Inventory[] INPUT = new Inventory[64];
    private static final byte[][] EXPECTED = new byte[64][];
    private static final byte[][] RESULTS = new byte[64][];

    private static URLClassLoader loader(String path) throws Exception {
        return new URLClassLoader(new URL[] {Path.of(path).toUri().toURL()}, ItemSnapshots.class.getClassLoader());
    }

    private static MethodHandle stacks(ClassLoader loader) throws Exception {
        var type = Class.forName(BRIDGE + "Snapshots", true, loader);
        if (type.getClassLoader() != loader) throw new AssertionError("Unexpected bridge on classpath");
        return MethodHandles.privateLookupIn(type, MethodHandles.lookup()).findStatic(type,
            "stacks", MethodType.methodType(byte[].class, Object.class));
    }

    private static byte[] encode(MethodHandle method, Inventory inventory) throws Throwable {
        return (byte[]) method.invokeExact((Object) inventory);
    }

    private static void prepare(String scenario) {
        var rng = new Random(37258);
        int slots = 41;
        for (int row = 0; row < INPUT.length; ++row) {
            var items = new ItemStack[slots];
            var bytes = ByteBuffer.allocate(4 + slots * 5);
            bytes.putInt(slots);
            for (int slot = 0; slot < slots; ++slot) {
                boolean present = !scenario.equals("sparse") || slot % 7 == 0;
                int id = switch (scenario) {
                    case "hot" -> rng.nextInt(10) == 0 ? rng.nextInt(BuiltInRegistries.SIZE) : rng.nextInt(32);
                    case "linear" -> (row * slots + slot) % BuiltInRegistries.SIZE;
                    case "uniform", "sparse" -> rng.nextInt(BuiltInRegistries.SIZE);
                    default -> throw new IllegalArgumentException(scenario);
                };
                items[slot] = new ItemStack(present ? BuiltInRegistries.item(id) : null);
                bytes.put((byte) (present ? 1 : 0));
                if (present) bytes.putInt(id);
            }
            INPUT[row] = new Inventory(items);
            EXPECTED[row] = Arrays.copyOf(bytes.array(), bytes.position());
        }
    }

    private static void verify() {
        for (int i = 0; i < RESULTS.length; ++i)
            if (!Arrays.equals(EXPECTED[i], RESULTS[i])) throw new AssertionError("Bad inventory " + i);
    }

    private static Meter.Variant variant(String name, MethodHandle method) throws Throwable {
        var variant = new Meter.Variant(name, n -> {
            long sum = 0;
            for (int i = 0; i < n; ++i) {
                byte[] bytes = encode(method, INPUT[i]);
                RESULTS[i] = bytes;
                sum += bytes.length + bytes[8];
            }
            return sum;
        });
        variant.work().batch(INPUT.length);
        verify();
        return variant;
    }

    private static void missing(MethodHandle method) throws Throwable {
        // Same ID and equality as a registered stack. Only the identity is new.
        var inventory = new Inventory(new ItemStack[] {new ItemStack(new Item(1))});
        try {
            encode(method, inventory);
            throw new AssertionError("Unexpected item alias");
        } catch (IllegalStateException expected) {
            if (!expected.getMessage().contains("registered after")) throw expected;
        }
    }

    public static void main(String[] args) throws Throwable {
        try (var old = loader(args[0]); var current = loader(args[1])) {
            MethodHandle before = stacks(old);
            MethodHandle after = stacks(current);
            for (String scenario : new String[] {"linear", "sparse", "uniform", "hot"}) {
                prepare(scenario);
                var a = variant("before", before);
                var b = variant("after", after);
                Meter.compareReset("inventory/identity/" + scenario + "/" + BuiltInRegistries.SIZE,
                    INPUT.length, () -> {
                        verify();
                        Arrays.fill(RESULTS, null);
                    }, a, b);
                verify();
            }
            missing(before);
            missing(after);
            if (BuiltInRegistries.traversals != 2) throw new AssertionError("Catalog rebuild");
        }
    }
}
