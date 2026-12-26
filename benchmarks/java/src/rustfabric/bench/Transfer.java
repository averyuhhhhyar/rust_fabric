package rustfabric.bench;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Random;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;
import static java.lang.foreign.ValueLayout.JAVA_LONG_UNALIGNED;
import static rustfabric.bench.Meter.Variant;

/** Development-only fixture. All arrays, direct buffers and arenas have one caller. */
@SuppressWarnings("restricted")
public final class Transfer {
    static {
        System.load(Path.of(System.getProperty("bench.library")).toAbsolutePath().toString());
    }

    private static native int scalar(int value);
    private static native long array(byte[] input, int mode, int seed);
    private static native long region(byte[] input, int mode, int seed);
    private static native long direct(ByteBuffer input, int mode, int seed);
    private static native void release();

    private static final Linker LINKER = Linker.nativeLinker();
    private static final SymbolLookup LIB = SymbolLookup.loaderLookup();
    private static final FunctionDescriptor STEP_TYPE = FunctionDescriptor.of(JAVA_INT, JAVA_INT);
    private static final FunctionDescriptor PEEK_TYPE = FunctionDescriptor.of(JAVA_LONG, ADDRESS);
    private static final MethodHandle STEP = link("interop_step", STEP_TYPE);
    private static final MethodHandle PEEK = link("bench_peek", PEEK_TYPE);
    // Only these two bounded leaves qualify. Neither allocates, blocks, calls
    // Java nor retains pointers. Variable-sized transfers are ordinary calls.
    private static final MethodHandle STEP_FAST = link("interop_step", STEP_TYPE, Linker.Option.critical(false));
    private static final MethodHandle PEEK_FAST = link("bench_peek", PEEK_TYPE, Linker.Option.critical(false));
    private static final MethodHandle PEEK_HEAP = link("bench_peek", PEEK_TYPE, Linker.Option.critical(true));
    private static final MethodHandle STEPS = link("bench_steps", FunctionDescriptor.of(JAVA_LONG, JAVA_INT, JAVA_INT));
    private static final MethodHandle TX = link("bench_transfer",
        FunctionDescriptor.of(JAVA_LONG, ADDRESS, JAVA_INT, JAVA_INT, JAVA_INT));
    private static final MethodHandle ALLOC = link("bench_allocate", FunctionDescriptor.of(ADDRESS, JAVA_INT));
    private static final MethodHandle FREE = link("bench_release", FunctionDescriptor.ofVoid(ADDRESS, JAVA_INT));

    private static MethodHandle link(String name, FunctionDescriptor signature, Linker.Option... options) {
        return LINKER.downcallHandle(LIB.find(name).orElseThrow(), signature, options);
    }

    private static int input;

    private static void calls() throws Throwable {
        for (int v : new int[] {0, 1, -7, Integer.MIN_VALUE, Integer.MAX_VALUE}) {
            int expected = 31 * v + 1;
            if (scalar(v) != expected || (int) STEP.invokeExact(v) != expected
                    || (int) STEP_FAST.invokeExact(v) != expected)
                throw new AssertionError("scalar mismatch");
        }
        Meter.compareReset("transition/int", 256, () -> input = 79,
            new Variant("java", n -> {
                int v = ++input;
                long sum = 0;
                for (int i = 0; i < n; ++i) {
                    v = 31 * v + 1;
                    sum += v;
                }
                return sum;
            }),
            new Variant("jni", n -> {
                int v = ++input;
                long sum = 0;
                for (int i = 0; i < n; ++i) {
                    v = scalar(v);
                    sum += v;
                }
                return sum;
            }),
            new Variant("ffm", n -> {
                int v = ++input;
                long sum = 0;
                for (int i = 0; i < n; ++i) {
                    v = (int) STEP.invokeExact(v);
                    sum += v;
                }
                return sum;
            }),
            new Variant("ffm-critical", n -> {
                int v = ++input;
                long sum = 0;
                for (int i = 0; i < n; ++i) {
                    v = (int) STEP_FAST.invokeExact(v);
                    sum += v;
                }
                return sum;
            }),
            new Variant("ffm-batch", n -> (long) STEPS.invokeExact(++input, n)));

        try (var arena = Arena.ofConfined()) {
            byte[] data = new byte[129];
            new Random(43).nextBytes(data);
            var bytes = MemorySegment.ofArray(data);
            var shared = arena.allocate(data.length, 8);
            shared.copyFrom(bytes);
            var heap = new MemorySegment[16];
            var nativeWords = new MemorySegment[16];
            for (int i = 0; i < 16; ++i) {
                heap[i] = bytes.asSlice(i * 8L + 1, 8);
                nativeWords[i] = shared.asSlice(i * 8L + 1, 8);
                long expected = heap[i].get(JAVA_LONG_UNALIGNED, 0);
                if ((long) PEEK.invokeExact(nativeWords[i]) != expected
                        || (long) PEEK_FAST.invokeExact(nativeWords[i]) != expected
                        || (long) PEEK_HEAP.invokeExact(heap[i]) != expected)
                    throw new AssertionError("peek mismatch");
            }
            Meter.compareReset("transition/load8", 256, () -> input = 23,
                new Variant("java-heap", n -> {
                    long v = ++input;
                    for (int i = 0; i < n; ++i) v = 31 * v + heap[(int) v & 15].get(JAVA_LONG_UNALIGNED, 0);
                    return v;
                }),
                new Variant("java-native", n -> {
                    long v = ++input;
                    for (int i = 0; i < n; ++i) v = 31 * v + nativeWords[(int) v & 15].get(JAVA_LONG_UNALIGNED, 0);
                    return v;
                }),
                new Variant("ffm", n -> {
                    long v = ++input;
                    for (int i = 0; i < n; ++i) v = 31 * v + (long) PEEK.invokeExact(nativeWords[(int) v & 15]);
                    return v;
                }),
                new Variant("ffm-critical", n -> {
                    long v = ++input;
                    for (int i = 0; i < n; ++i) v = 31 * v + (long) PEEK_FAST.invokeExact(nativeWords[(int) v & 15]);
                    return v;
                }),
                new Variant("ffm-heap-critical", n -> {
                    long v = ++input;
                    for (int i = 0; i < n; ++i) v = 31 * v + (long) PEEK_HEAP.invokeExact(heap[(int) v & 15]);
                    return v;
                }));
        }
    }

    private enum Route {
        JAVA_HEAP, JNI_ARRAY, JNI_REGION, FFM_COPY,
        JAVA_NATIVE, JNI_DIRECT, FFM_CONFINED, FFM_SHARED, FFM_OWNED
    }

    private static final int READ = 0, WRITE = 1, ROUND = 2;
    private static final int[] SIZES = {0, 8, 16, 32, 64, 128, 256, 512, 1024, 4096, 16384,
        65536, 262144, 1 << 20, 4 << 20, 16 << 20, 64 << 20};

    private final int size;
    private final byte[] heapBytes;
    private final MemorySegment heap;
    private final MemorySegment confined;
    private final MemorySegment shared;
    private final MemorySegment owned;
    private final ByteBuffer directView;
    private int seed;

    private Transfer(int size, Arena local, Arena sharedArena, MemorySegment address) {
        this.size = size;
        heapBytes = new byte[size];
        heap = MemorySegment.ofArray(heapBytes);
        confined = local.allocate(Math.max(1, size), 64).asSlice(0, size);
        shared = sharedArena.allocate(Math.max(1, size), 64).asSlice(0, size);
        owned = address.reinterpret(size, local, null);
        directView = confined.asByteBuffer();
    }

    private void reset() {
        seed = 17;
        new Random(991).nextBytes(heapBytes);
        confined.copyFrom(heap);
        shared.copyFrom(heap);
        owned.copyFrom(heap);
    }

    private MemorySegment carrier(Route route) {
        return switch (route) {
            case JAVA_HEAP, JNI_ARRAY, JNI_REGION, FFM_COPY -> heap;
            case JAVA_NATIVE, JNI_DIRECT, FFM_CONFINED -> confined;
            case FFM_SHARED -> shared;
            case FFM_OWNED -> owned;
        };
    }

    private long javaHeap(int mode, int value) {
        long sum = 0;
        if (mode == READ) {
            for (byte b : heapBytes) sum += b & 255;
        } else if (mode == WRITE) {
            Arrays.fill(heapBytes, (byte) value);
        } else {
            for (int i = 0; i < size; ++i) heapBytes[i] ^= (byte) value;
        }
        return sum;
    }

    private long javaNative(int mode, int value) {
        long sum = 0;
        if (mode == READ) {
            for (int i = 0; i < size; ++i) sum += confined.get(JAVA_BYTE, i) & 255;
        } else if (mode == WRITE) {
            confined.fill((byte) value);
        } else {
            for (int i = 0; i < size; ++i)
                confined.set(JAVA_BYTE, i, (byte) (confined.get(JAVA_BYTE, i) ^ value));
        }
        return sum;
    }

    private long batch(Route route, int mode, int count) throws Throwable {
        var buffer = carrier(route);
        long checksum = 0;
        for (int i = 0; i < count; ++i) {
            seed = seed * 1664525 + 1013904223;
            int at = size == 0 ? 0 : (seed >>> 1) % size;
            if (mode == READ && size != 0) buffer.set(JAVA_BYTE, at, (byte) seed);
            checksum += switch (route) {
                case JAVA_HEAP -> javaHeap(mode, seed);
                case JAVA_NATIVE -> javaNative(mode, seed);
                case JNI_ARRAY -> array(heapBytes, mode, seed);
                case JNI_REGION -> region(heapBytes, mode, seed);
                case JNI_DIRECT -> direct(directView, mode, seed);
                case FFM_COPY -> {
                    if (mode != WRITE) confined.copyFrom(heap);
                    long result = (long) TX.invokeExact(confined, size, mode, seed);
                    if (mode != READ) heap.copyFrom(confined);
                    yield result;
                }
                case FFM_CONFINED, FFM_SHARED, FFM_OWNED -> (long) TX.invokeExact(buffer, size, mode, seed);
            };
            if (mode != READ && size != 0) checksum += buffer.get(JAVA_BYTE, at) & 255;
        }
        return checksum;
    }

    private void check(Route route, int mode, int step, byte[] expected, long sum, long actual) {
        long mismatch = carrier(route).mismatch(MemorySegment.ofArray(expected));
        if (sum != actual || mismatch != -1)
            throw new AssertionError(route + " mode=" + mode + " bytes=" + size + " step=" + step
                + " actual=" + actual + " expected=" + sum + " mismatch=" + mismatch);
    }

    /** Check each operation before a later write can hide a fault, then replay as a batch. */
    private void verify(Route route, int mode, byte[] expected) throws Throwable {
        reset();
        System.arraycopy(heapBytes, 0, expected, 0, size);
        int state = seed;
        long total = 0;
        for (int i = 0; i < 3; i++) {
            state = state * 1664525 + 1013904223;
            long sum = 0;
            if (size != 0) {
                int at = (state >>> 1) % size;
                if (mode == READ) {
                    expected[at] = (byte) state;
                    for (byte b : expected) sum += Byte.toUnsignedInt(b);
                } else {
                    for (int j = 0; j < size; j++)
                        expected[j] = (byte) ((mode == WRITE ? 0 : expected[j]) ^ state);
                    sum = Byte.toUnsignedInt(expected[at]);
                }
            }
            check(route, mode, i, expected, sum, batch(route, mode, 1));
            total += sum;
        }
        reset();
        check(route, mode, 3, expected, total, batch(route, mode, 3));
    }

    private void verifyAll() throws Throwable {
        var expected = new byte[size];
        for (Route route : Route.values()) {
            for (int mode : new int[] {READ, WRITE, ROUND}) verify(route, mode, expected);
        }
        // Each native entry point must reject an invalid operation without
        // changing the buffer. FFM_COPY stages into the confined segment.
        reset();
        System.arraycopy(heapBytes, 0, expected, 0, size);
        int invalid = -1;
        check(Route.JNI_ARRAY, invalid, 0, expected, -1, array(heapBytes, invalid, seed));
        check(Route.JNI_REGION, invalid, 0, expected, -1, region(heapBytes, invalid, seed));
        check(Route.JNI_DIRECT, invalid, 0, expected, -1, direct(directView, invalid, seed));
        for (var route : new Route[] {Route.FFM_CONFINED, Route.FFM_SHARED, Route.FFM_OWNED}) {
            long code = (long) TX.invokeExact(carrier(route), size, invalid, seed);
            check(route, invalid, 0, expected, -1, code);
        }
        System.out.println("Verified all transfer routes for " + size + " bytes");
    }

    private void measure(String family, String operation) throws Throwable {
        int mode = switch (operation) {
            case "read" -> READ;
            case "write" -> WRITE;
            case "round" -> ROUND;
            default -> throw new IllegalArgumentException("Expected read, write or round");
        };
        Route[] routes = switch (family) {
            case "heap" -> new Route[] {Route.JAVA_HEAP, Route.JNI_ARRAY, Route.JNI_REGION, Route.FFM_COPY};
            case "native" -> new Route[] {Route.JAVA_NATIVE, Route.JNI_DIRECT, Route.FFM_CONFINED,
                Route.FFM_SHARED, Route.FFM_OWNED};
            default -> throw new IllegalArgumentException("Expected heap or native");
        };
        var variants = new Variant[routes.length];
        byte[] expected = new byte[size];
        for (int i = 0; i < routes.length; ++i) {
            var route = routes[i];
            verify(route, mode, expected);
            variants[i] = new Variant(route.name(), n -> batch(route, mode, n));
        }
        int operations = Math.clamp(16384 / Math.max(1, size), 1, 256);
        Meter.compareReset(family + "/" + operation + "/" + size, operations, this::reset, variants);
    }

    @FunctionalInterface
    private interface Task {
        void run(Transfer fixture) throws Throwable;
    }

    private static void run(int size, Task task) throws Throwable {
        if (size < 0 || size > 64 << 20) throw new IllegalArgumentException("Invalid payload size");
        var address = (MemorySegment) ALLOC.invokeExact(size);
        if (address.address() == 0) throw new OutOfMemoryError("Rust buffer allocation failed");
        try (var local = Arena.ofConfined(); var shared = Arena.ofShared()) {
            var fixture = new Transfer(size, local, shared, address);
            task.run(fixture);
        } finally {
            // No view can outlive its owner. Release the native allocation
            // only after the confined and shared arenas have closed.
            FREE.invokeExact(address, size);
            release();
        }
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 1 && args[0].equals("calls")) {
            calls();
            return;
        }
        if (args.length == 1 && args[0].equals("verify")) {
            for (int size : new int[] {-1, (64 << 20) + 1}) {
                var address = (MemorySegment) ALLOC.invokeExact(size);
                if (address.address() != 0) throw new AssertionError("Accepted " + size + " bytes");
            }
            for (int size : SIZES) run(size, Transfer::verifyAll);
            for (int size : new int[] {1, 7, 9, 31, 33, 4095, 4097}) run(size, Transfer::verifyAll);
            return;
        }
        if (args.length < 3) throw new IllegalArgumentException(
            "Expected calls, verify or <heap|native> <read|write|round> <all|sizes...>");
        Task measure = fixture -> fixture.measure(args[0], args[1]);
        if (args.length == 3 && args[2].equals("all")) {
            for (int size : SIZES) run(size, measure);
        } else {
            for (int i = 2; i < args.length; i++) run(Integer.parseInt(args[i]), measure);
        }
    }
}
