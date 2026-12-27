import dev.example.Mesh;
import dev.example.TextWindows;
import java.io.IOException;
import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.nio.ByteOrder;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.StandardOpenOption;
import java.util.Arrays;
import java.util.concurrent.CompletableFuture;
import static java.lang.foreign.ValueLayout.*;

final class Segments {
    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    static void reject(Class<? extends RuntimeException> expected, Runnable action) {
        try {
            action.run();
            throw new AssertionError("Accepted invalid call, expected " + expected);
        } catch (RuntimeException error) {
            if (!expected.isInstance(error)) throw new AssertionError("Wrong rejection", error);
        }
    }

    static void arrays() {
        var target = new int[]{1, 2, 3};
        var left = new int[]{42, -1, 0};
        check(Mesh.accumulate(left, new int[]{3, 2, 1}, target) == 41);
        check(Arrays.equals(target, new int[]{40, -1, 2}));
        check(Mesh.accumulate(left, left, target) == 41);
        reject(IllegalArgumentException.class, () -> Mesh.accumulate(target, left, target));
        var empty = new int[0];
        check(Mesh.accumulate(empty, empty, empty) == 0);
        reject(IllegalStateException.class, () -> Mesh.ordinary(target));
        check(target[0] == 40); // A failed array copy never commits staged writes.
        byte[] bytes = {0};
        short[] shorts = {0};
        char[] chars = {0};
        long[] longs = {0};
        float[] floats = {0};
        double[] doubles = {0};
        Mesh.mutate(bytes, shorts, chars, longs, floats, doubles);
        check(bytes[0] == -53 && shorts[0] == -1234 && chars[0] == 0xd83d);
        check(longs[0] == Long.MIN_VALUE && floats[0] == -1.5f && doubles[0] == Double.MAX_VALUE);
    }

    static void textWindows() {
        var empty = new char[0];
        check(TextWindows.encode(empty, empty, 42) == 42);
        check(TextWindows.read(empty, new int[0], true, false) == -2);

        char[] text = {'x', 0xd83d, 0xde00, 0xdc00};
        var original = text.clone();
        reject(IllegalArgumentException.class, () -> TextWindows.encode(text, text, 0));
        reject(NullPointerException.class, () -> TextWindows.encode(text, null, 0));
        reject(NullPointerException.class, () -> TextWindows.read(text, null, false, false));
        int[] records = {17, 23};
        reject(IllegalStateException.class, () -> TextWindows.read(text, records, false, false));
        check(Arrays.equals(text, original) && Arrays.equals(records, new int[]{17, 23}));

        var output = new char[text.length];
        check(TextWindows.encode(text, output, 34) == 34);
        check(Arrays.equals(output, original) && Arrays.equals(text, original));
        check(TextWindows.read(text, records, false, true) == -3);
        check(Arrays.equals(records, new int[]{4, 2}));
        check(Arrays.equals(text, new char[]{0xdc00, 0xde00, 0xd83d, 'x'}));
    }

    // The first direct call initializes the ownership check. It must not
    // inherit caller state merely to compare thread identities.
    static void firstDirectCall() {
        Mesh.fill(new int[0], 0);
        try (var arena = Arena.ofConfined()) {
            var target = arena.allocate(JAVA_INT);
            var caller = new InheritableThreadLocal<Object>() {
                @Override protected Object childValue(Object value) {
                    throw new AssertionError("Segment validation inherited caller state");
                }
            };
            caller.set(new Object());
            try {
                Mesh.fill(target, 42);
            } finally {
                caller.remove();
            }
            check(target.get(JAVA_INT, 0) == 42);
        }
    }

    static void confined() {
        MemorySegment closed;
        try (var arena = Arena.ofConfined(); var shared = Arena.ofShared()) {
            var slab = arena.allocate(128, Long.BYTES);
            var a = slab.asSlice(0, 32);
            var b = slab.asSlice(32, 32);
            var dst = slab.asSlice(64, 32);
            closed = a;
            Mesh.fill(a, 57);
            Mesh.fill(b, 8);
            Mesh.fill(dst, -11);
            check(Mesh.accumulate(a.asReadOnly(), b, dst) == 304);
            check(Mesh.accumulate(a, a, dst) == 304);
            for (int i = 0; i < 8; ++i) check(dst.getAtIndex(JAVA_INT, i) == 38);
            var alias = slab.asSlice(28, 32);
            reject(IllegalArgumentException.class, () -> Mesh.accumulate(a, b, alias));
            reject(IllegalArgumentException.class, () -> Mesh.accumulate(dst, b, dst));
            reject(IllegalArgumentException.class, () -> Mesh.fill(dst.asReadOnly(), 0));
            reject(IllegalArgumentException.class, () -> Mesh.fill(slab.asSlice(1, 4), 0));
            reject(IllegalArgumentException.class, () -> Mesh.fill(slab.asSlice(0, 3), 0));
            reject(IllegalArgumentException.class, () -> Mesh.fill(shared.allocate(4, 4), 0));
            reject(IllegalArgumentException.class, () -> Mesh.fill(MemorySegment.ofArray(new int[1]), 0));
            reject(NullPointerException.class, () -> Mesh.fill((MemorySegment) null, 0));
            Mesh.fill(MemorySegment.NULL, 0);
            CompletableFuture.runAsync(() -> reject(WrongThreadException.class, () -> Mesh.fill(a, 0))).join();
            // Alignment and byte order constraints apply to typed elements only.
            var opposite = ByteOrder.nativeOrder() == ByteOrder.BIG_ENDIAN
                ? ByteOrder.LITTLE_ENDIAN : ByteOrder.BIG_ENDIAN;
            var raw = JAVA_INT_UNALIGNED.withOrder(opposite);
            a.set(raw, 1, 0xdeadbeef);
            Mesh.copy(a.asSlice(1, 4), b.asSlice(3, 4), 2, 2);
            check(b.get(raw, 3) == 0xdeadbeef);
            Mesh.copy(MemorySegment.NULL, MemorySegment.NULL, 0, 5);
            reject(IllegalStateException.class, () -> Mesh.copy(a, b, 900, 128));
            Mesh.fill(b, 99);
            check(b.get(JAVA_INT, 0) == 99); // Panic released the native borrow.
        }
        reject(IllegalStateException.class, () -> Mesh.fill(closed, 0));
    }

    static void primitiveSlices() {
        try (var arena = Arena.ofConfined()) {
            var slab = arena.allocate(64, 8).fill((byte) 0x5a);
            var expected = arena.allocate(64, 8).fill((byte) 0x5a);
            var bytes = slab.asSlice(1, 1);
            var shorts = slab.asSlice(4, 2);
            var chars = slab.asSlice(10, 2);
            var longs = slab.asSlice(16, 8);
            var floats = slab.asSlice(28, 4);
            var doubles = slab.asSlice(40, 8);

            // Reject a bad final argument before touching earlier outputs.
            for (var bad : new MemorySegment[]{doubles.asReadOnly(), slab.asSlice(41, 8),
                    doubles.asSlice(0, 7), longs}) {
                reject(IllegalArgumentException.class,
                    () -> Mesh.mutate(bytes, shorts, chars, longs, floats, bad));
                check(slab.mismatch(expected) == -1);
            }
            Mesh.mutate(bytes, shorts, chars, longs, floats, doubles);
            expected.set(JAVA_BYTE, 1, (byte) -53);
            expected.set(JAVA_SHORT, 4, (short) -1234);
            expected.set(JAVA_CHAR, 10, (char) 0xd83d);
            expected.set(JAVA_LONG, 16, Long.MIN_VALUE);
            expected.set(JAVA_FLOAT, 28, -1.5f);
            expected.set(JAVA_DOUBLE, 40, Double.MAX_VALUE);
            check(slab.mismatch(expected) == -1);
        }
    }

    static void mapped() throws IOException {
        var path = Files.createTempFile("rust-fabric-segment-", ".bin");
        try {
            Files.write(path, new byte[Integer.BYTES]);
            try (var file = FileChannel.open(path, StandardOpenOption.READ, StandardOpenOption.WRITE);
                    var arena = Arena.ofConfined()) {
                var segment = file.map(FileChannel.MapMode.READ_WRITE, 0, Integer.BYTES, arena);
                segment.set(JAVA_INT, 0, 41);
                reject(IllegalArgumentException.class, () -> Mesh.fill(segment, 42));
                check(segment.get(JAVA_INT, 0) == 41);
            }
        } finally {
            Files.delete(path);
        }
    }

    public static void main(String[] args) throws IOException {
        arrays();
        textWindows();
        firstDirectCall();
        confined();
        primitiveSlices();
        mapped();
        var workers = new CompletableFuture<?>[8];
        for (int w = 0; w < workers.length; ++w) {
            int worker = w;
            workers[w] = CompletableFuture.runAsync(() -> {
                try (var arena = Arena.ofConfined()) {
                    var data = arena.allocate(4096L * Integer.BYTES, Integer.BYTES);
                    for (int i = 0; i < 1024; ++i) {
                        int value = (worker << 16) + i;
                        Mesh.fill(data, value);
                        check(data.getAtIndex(JAVA_INT, i * 4) == value);
                    }
                }
            });
        }
        CompletableFuture.allOf(workers).join();
        System.out.println("8192 concurrent confined transfers passed");
    }
}
