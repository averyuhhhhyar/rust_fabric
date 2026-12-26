package probe;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.util.Arrays;
import java.util.Random;
import java.util.concurrent.CompletableFuture;
import net.minecraft.world.level.chunk.DataLayer;

import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static combined.SectionRead.*;

/** Link to the managed Minecraft DataLayer, without starting a world. */
public final class LightProbe {
    private static final int OFFSET = 13;
    private static final int SIZE = 2 * LIGHT_BYTES + 2 * OFFSET;
    private static final byte GUARD = (byte) 0xad;

    private static void check(boolean valid) {
        if (!valid) throw new AssertionError();
    }

    private static void rejects(Class<? extends Throwable> type, Runnable action) {
        try {
            action.run();
        } catch (RuntimeException failure) {
            if (type.isInstance(failure)) return;
            throw failure;
        }
        throw new AssertionError("Expected " + type);
    }

    private static void constants(MemorySegment out) {
        check(light(null, out, -1) == LIGHT_ABSENT);
        check(light(null, null, Long.MAX_VALUE) == LIGHT_ABSENT);
        for (int value = 0; value < 16; ++value) {
            var lazy = new DataLayer(value);
            check(light(lazy, out, -1) == value);
            check(lazy.isDefinitelyHomogenous());
            byte[] bytes = new byte[LIGHT_BYTES];
            Arrays.fill(bytes, (byte) (value * 17));
            var dense = new DataLayer(bytes);
            check(!dense.isDefinitelyHomogenous());
            check(light(dense, out, Long.MAX_VALUE) == value);
        }
        rejects(IllegalArgumentException.class, () -> light(new DataLayer(16), out, 0));
    }

    private static void decode(DataLayer layer, MemorySegment out, int offset) {
        check(light(layer, out, offset) == LIGHT_DENSE);
        for (int i = 0; i < 4096; ++i) {
            int expected = layer.get(i & 15, i >>> 8, i >>> 4 & 15);
            int data = out.get(JAVA_BYTE, offset + i / 2);
            check((data >> (4 * (i & 1)) & 15) == expected);
        }
    }

    private static void pair(MemorySegment out) {
        out.fill(GUARD);
        constants(out);
        for (int i = 0; i < SIZE; ++i) check(out.get(JAVA_BYTE, i) == GUARD);
        var block = new byte[LIGHT_BYTES];
        var sky = new byte[LIGHT_BYTES];
        Arrays.fill(block, (byte) 0x42); // Equal bytes, unequal nibbles.
        Arrays.fill(sky, (byte) 0xff);
        sky[sky.length - 1] = 0x0f;
        decode(new DataLayer(block), out, OFFSET);
        decode(new DataLayer(sky), out, OFFSET + LIGHT_BYTES);
        var written = out.toArray(JAVA_BYTE);
        for (int i = 0; i < OFFSET; ++i) {
            check(written[i] == GUARD && written[SIZE - i - 1] == GUARD);
        }
        Arrays.fill(block, (byte) 0);
        Arrays.fill(sky, (byte) 0);
        constants(out); // A stale payload is ignored, never overwritten or zeroed.
        check(Arrays.equals(written, out.toArray(JAVA_BYTE)));

        var random = new Random(80);
        for (int i = 0; i < 64; ++i) {
            random.nextBytes(block);
            decode(new DataLayer(block), out, i);
        }
    }

    private static DataLayer dense() {
        var layer = new DataLayer();
        layer.set(3, 8, 13, 9);
        return layer;
    }

    public static void main(String[] args) {
        check(LIGHT_BYTES == 2048 && LIGHT_ABSENT == -1 && LIGHT_DENSE == 16);
        var owner = Arena.ofConfined();
        var out = owner.allocate(SIZE);
        try (owner) {
            pair(out);
            pair(MemorySegment.ofArray(new byte[SIZE]));
            var content = out.toArray(JAVA_BYTE);
            rejects(IndexOutOfBoundsException.class, () -> light(dense(), out, -1));
            rejects(IndexOutOfBoundsException.class, () -> light(dense(), out, Long.MAX_VALUE));
            rejects(IndexOutOfBoundsException.class, () -> light(dense(), out, SIZE - LIGHT_BYTES + 1));
            rejects(IllegalArgumentException.class, () -> light(dense(), out.asReadOnly(), 0));
            CompletableFuture.runAsync(() -> {
                // Only the forbidden destination crosses threads. The worker
                // creates its own independent DataLayer with no world owner.
                rejects(WrongThreadException.class, () -> light(dense(), out, 0));
            }).join();
            check(Arrays.equals(content, out.toArray(JAVA_BYTE)));
        }
        rejects(IllegalStateException.class, () -> light(dense(), out, 0));
        constants(out); // A zero-byte result may use even a closed segment.
    }
}
