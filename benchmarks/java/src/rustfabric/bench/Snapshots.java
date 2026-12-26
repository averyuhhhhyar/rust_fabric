package rustfabric.bench;

import dev.rustfabric.usage.InventoryChecks;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.VarHandle;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Arrays;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.item.ItemStack;

import static rustfabric.bench.Meter.Variant;

/** Compare complete, independently owned byte[] snapshots for the selected display fields. */
public final class Snapshots {
    private static final int CACHE_LIMIT = 8192;
    private static final ThreadLocal<ByteArrayOutputStream> STREAM = new ThreadLocal<>();

    private static byte[] reuse(Inventory inventory) throws IOException {
        ByteArrayOutputStream bytes = STREAM.get();
        if (bytes == null) bytes = new ByteArrayOutputStream(512);
        else STREAM.set(null);
        try {
            try (var out = new DataOutputStream(bytes)) {
                int size = inventory.getContainerSize();
                out.writeInt(size);
                for (int i = 0; i < size; ++i) {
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
        } finally {
            if (bytes.size() <= CACHE_LIMIT / 2) {
                bytes.reset();
                STREAM.set(bytes);
            }
        }
    }

    private static final class Writer {
        private static final VarHandle INT =
            MethodHandles.byteArrayViewVarHandle(int[].class, ByteOrder.BIG_ENDIAN);
        // No game, class loader or native memory references in the cache.
        private static final ThreadLocal<byte[]> CACHE = new ThreadLocal<>();

        private byte[] bytes;
        private int used;

        private Writer() {
            bytes = CACHE.get();
            if (bytes == null) bytes = new byte[512];
            else CACHE.set(null);
        }

        private void reserve(int n) {
            if (n <= bytes.length - used) return;
            int required = Math.addExact(used, n);
            bytes = Arrays.copyOf(bytes, Math.max(bytes.length * 2, required));
        }

        private void flag(boolean present) {
            reserve(1);
            bytes[used++] = (byte) (present ? 1 : 0);
        }

        private void integer(int value) {
            reserve(4);
            INT.set(bytes, used, value);
            used += 4;
        }

        private void jdk(String s) {
            byte[] utf8 = s.getBytes(StandardCharsets.UTF_8);
            integer(utf8.length);
            reserve(utf8.length);
            System.arraycopy(utf8, 0, bytes, used, utf8.length);
            used += utf8.length;
        }

        private void utf8(String s) {
            int sizeOffset = used;
            integer(0);
            reserve(s.length());
            for (int i = 0; i < s.length(); ++i) {
                char c = s.charAt(i);
                if (c < 128) {
                    reserve(1);
                    bytes[used++] = (byte) c;
                } else if (c < 2048) {
                    reserve(2);
                    bytes[used++] = (byte) (192 | c >> 6);
                    bytes[used++] = (byte) (128 | c & 63);
                } else if (!Character.isSurrogate(c)) {
                    reserve(3);
                    bytes[used++] = (byte) (224 | c >> 12);
                    bytes[used++] = (byte) (128 | c >> 6 & 63);
                    bytes[used++] = (byte) (128 | c & 63);
                } else if (i + 1 < s.length() && Character.isSurrogatePair(c, s.charAt(i + 1))) {
                    int code = Character.toCodePoint(c, s.charAt(++i));
                    reserve(4);
                    bytes[used++] = (byte) (240 | code >> 18);
                    bytes[used++] = (byte) (128 | code >> 12 & 63);
                    bytes[used++] = (byte) (128 | code >> 6 & 63);
                    bytes[used++] = (byte) (128 | code & 63);
                } else {
                    reserve(1);
                    bytes[used++] = '?';
                }
            }
            INT.set(bytes, sizeOffset, used - sizeOffset - 4);
        }

        private static byte[] encode(Inventory inventory, boolean direct) {
            var out = new Writer();
            try {
                int size = inventory.getContainerSize();
                out.integer(size);
                for (int i = 0; i < size; ++i) {
                    ItemStack stack = inventory.getItem(i);
                    boolean present = !stack.isEmpty();
                    out.flag(present);
                    if (present) {
                        out.integer(stack.getCount());
                        String name = stack.getHoverName().getString();
                        if (direct) out.utf8(name);
                        else out.jdk(name);
                    }
                }
                return Arrays.copyOf(out.bytes, out.used);
            } finally {
                if (out.bytes.length <= CACHE_LIMIT) CACHE.set(out.bytes);
            }
        }
    }

    @FunctionalInterface
    private interface Encode {
        byte[] apply(Inventory inventory) throws IOException;
    }

    private final Inventory[] inputs = new Inventory[32];
    private final byte[][] ring = new byte[8][];
    private int step;

    private Snapshots(String pattern) {
        for (int i = 0; i < inputs.length; ++i) {
            var stacks = new ItemStack[41];
            for (int j = 0; j < stacks.length; ++j) {
                boolean empty = switch (pattern) {
                    case "empty" -> true;
                    case "sparse" -> (i + j * 3) % 8 != 0;
                    case "large" -> i != j;
                    default -> false;
                };
                String name = switch (pattern) {
                    case "emoji" -> "⛏ 💎 " + j;
                    case "accent" -> "Épée " + i;
                    case "cjk" -> "石の剣" + i;
                    case "broken" -> "\udc01�\uD800";
                    case "large" -> empty ? "" : "A".repeat(16 * 1024 + i);
                    case "empty", "sparse", "full" -> "Block " + j;
                    default -> throw new IllegalArgumentException(pattern);
                };
                stacks[j] = new ItemStack(empty, (i + j) % 64 + 1, () -> name);
            }
            inputs[i] = new Inventory(stacks);
        }
    }

    private long batch(Encode encoder, int n) throws IOException {
        long check = 0;
        for (int i = 0; i < n; ++i) {
            byte[] data = encoder.apply(inputs[step & 31]);
            // The return value escapes as it would when passed to native code.
            ring[step & 7] = data;
            check += data.length + data[(step & Integer.MAX_VALUE) % data.length];
            step++;
        }
        return check;
    }

    private Variant variant(String label, Encode encoder) throws IOException {
        for (var inventory : inputs) {
            int mismatch = Arrays.mismatch(InventoryChecks.reference(inventory), encoder.apply(inventory));
            if (mismatch >= 0) throw new AssertionError(label + " mismatch at " + mismatch);
        }
        return new Variant(label, count -> batch(encoder, count));
    }

    private void reset() {
        step = 0;
        Arrays.fill(ring, null);
    }

    private void run(String pattern) throws Throwable {
        Meter.compareReset("display/" + pattern, pattern.equals("large") ? 1 : 16, this::reset,
           variant("streams", InventoryChecks::reference),
           variant("reused-stream", Snapshots::reuse),
           variant("scratch-jdk", v -> Writer.encode(v, false)),
           variant("scratch-utf8", v -> Writer.encode(v, true)),
           variant("packaged", InventoryChecks::generated));
    }

    // Only the private serializer is loaded. Initializing two NativeBridge
    // classes would also load the same native library into two class loaders.
    private record Packaged(MethodHandle encode) implements Encode {
        private static Packaged load(URLClassLoader loader) throws ReflectiveOperationException {
            Class<?> codec = Class.forName("dev.rustfabric.usage.NativeBridge$Snapshots", true, loader);
            if (codec.getClassLoader() != loader) throw new AssertionError("Unexpected parent codec");
            var lookup = MethodHandles.privateLookupIn(codec, MethodHandles.lookup());
            return new Packaged(lookup.findStatic(codec, "stacks",
                MethodType.methodType(byte[].class, Object.class)));
        }

        @Override public byte[] apply(Inventory inventory) throws IOException {
            try {
                return (byte[]) encode.invokeExact((Object) inventory);
            } catch (IOException | RuntimeException | Error ex) {
                throw ex;
            } catch (Throwable ex) {
                throw new AssertionError(ex);
            }
        }
    }

    private static URLClassLoader child(Path path) throws IOException {
        return new URLClassLoader(new URL[] {path.toRealPath().toUri().toURL()}, Snapshots.class.getClassLoader());
    }

    public static void main(String[] args) throws Throwable {
        if (args.length >= 3 && args[0].equals("compare")) {
            Path dir = Path.of(args[1]);
            try (var oldLoader = child(dir.resolve("before.jar"));
                    var newLoader = child(dir.resolve("after.jar"))) {
                var before = Packaged.load(oldLoader);
                var after = Packaged.load(newLoader);
                for (int i = 2; i < args.length; ++i) {
                    var fixture = new Snapshots(args[i]);
                    int count = args[i].equals("large") ? 1 : 16;
                    Meter.compareReset("packaged/" + args[i], count, fixture::reset,
                        fixture.variant("before", before), fixture.variant("after", after));
                }
            }
            return;
        }
        if (args.length == 0) args = new String[] {"empty", "sparse", "full", "emoji", "accent", "cjk", "broken", "large"};
        for (var pattern : args) new Snapshots(pattern).run(pattern);
    }
}
