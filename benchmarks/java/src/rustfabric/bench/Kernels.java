package rustfabric.bench;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Random;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_INT;

/** Isolate X-Z-Y block-state transformations and the cost of staging an actual input and output. */
@SuppressWarnings("restricted")
public final class Kernels {
    private static final int MATCH = 7001, NEW = 4113, GUARD = 0x3c3c3c3c;
    private static final int REPLACE = 0, REMAP = 1, COMPACT = 2;

    static {
        System.load(Path.of(System.getProperty("bench.library")).toAbsolutePath().toString());
    }

    private static final MethodHandle TRANSFORM = downcall("bench_sections",
        FunctionDescriptor.of(JAVA_INT, ADDRESS, JAVA_INT, ADDRESS, JAVA_INT, ADDRESS,
            JAVA_INT, JAVA_INT, JAVA_INT, JAVA_INT, JAVA_INT));
    private static final MethodHandle AVX2 = downcall("bench_avx2", FunctionDescriptor.of(JAVA_INT));
    private static final MethodHandle VECTOR = vector();

    private static MethodHandle downcall(String symbol, FunctionDescriptor descriptor) {
        return Linker.nativeLinker().downcallHandle(SymbolLookup.loaderLookup().find(symbol).orElseThrow(),
            descriptor);
    }

    private static MethodHandle vector() {
        if (!Boolean.getBoolean("bench.vector")) return null;
        try {
            var type = Class.forName("rustfabric.bench.KernelVectors");
            int lanes = (int) MethodHandles.lookup().findStatic(type, "lanes", MethodType.methodType(int.class))
                .invokeExact();
            if (lanes < 1 || lanes > 64) throw new AssertionError("Unsupported vector size");
            System.out.println("KERNEL_VECTOR_LANES " + lanes);
            return MethodHandles.lookup().findStatic(type, "transform", MethodType.methodType(int.class,
                int.class, int[].class, int[].class, int[].class, int[].class,
                int.class, int.class, int.class, int.class));
        } catch (Throwable error) {
            throw new ExceptionInInitializerError(error);
        }
    }

    private final int width, depth, height, n;
    private final int[] input;
    private final int[] indices = new int[64];
    private final int[] table = new int[32768];
    private final int[] out, expected;
    private final MemorySegment src, palette, data, storage, inputArray, outputArray;
    private final String label;
    private int words, cursor;

    private Kernels(Arena arena, int w, int h, int d, int rate) {
        width = w;
        depth = d;
        height = h;
        n = width * height * depth;
        label = width + "x" + height + "x" + depth + "/" + rate;
        input = new int[n];
        out = new int[4 * n];
        expected = new int[4 * n];
        inputArray = MemorySegment.ofArray(input);
        outputArray = MemorySegment.ofArray(out);
        Arrays.setAll(table, i -> i % 5 == 0 ? -1 : (i * 273 + 331) % 32768);
        var random = new Random(30451);
        Arrays.setAll(input, i -> {
            if (i < rate * n / 100) return MATCH;
            int raw = random.nextInt(table.length);
            return switch (i % 32) {
                case 0 -> -1;
                case 1 -> Integer.MIN_VALUE;
                case 2 -> Integer.MAX_VALUE;
                case 3 -> table.length;
                default -> raw == MATCH ? raw - 1 : raw;
            };
        });
        for (int i = input.length - 1; i > 0; --i) {
            int j = random.nextInt(i + 1);
            int item = input[i];
            input[i] = input[j];
            input[j] = item;
        }
        // Four bytes of offset test valid, non-vector-aligned native loads.
        src = arena.allocate(inputArray.byteSize() + 4, 64).asSlice(4);
        src.copyFrom(inputArray);
        palette = arena.allocateFrom(JAVA_INT, table);
        storage = arena.allocate(outputArray.byteSize() + 8, 64);
        data = storage.asSlice(4, outputArray.byteSize());
    }

    private void reference(int op) {
        words = 0;
        Arrays.fill(expected, GUARD);
        for (int y = 0; y < height; ++y) {
            for (int z = 0; z < depth; ++z) {
                for (int x = 0; x < width; ++x) {
                    int raw = input[x + width * (z + depth * y)];
                    switch (op) {
                        case REPLACE -> expected[words++] = raw == MATCH ? NEW : raw;
                        case REMAP -> expected[words++] = raw >= 0 && raw < table.length ? table[raw] : -1;
                        case COMPACT -> {
                            if (raw != MATCH) continue;
                            expected[words++] = x - 1234;
                            expected[words++] = y - 63;
                            expected[words++] = z + 3210;
                            expected[words++] = NEW;
                        }
                        default -> throw new AssertionError(op);
                    }
                }
            }
        }
    }

    private int scalar(int op, boolean resident) {
        int count = 0;
        for (int i = 0; i < n; ++i) {
            int raw = resident ? src.getAtIndex(JAVA_INT, i) : input[i];
            if (op == COMPACT) {
                if (raw == MATCH) {
                    int plane = i / width;
                    if (resident) {
                        data.setAtIndex(JAVA_INT, count++, i % width - 1234);
                        data.setAtIndex(JAVA_INT, count++, plane / depth - 63);
                        data.setAtIndex(JAVA_INT, count++, plane % depth + 3210);
                        data.setAtIndex(JAVA_INT, count++, NEW);
                    } else {
                        out[count++] = i % width - 1234;
                        out[count++] = plane / depth - 63;
                        out[count++] = plane % depth + 3210;
                        out[count++] = NEW;
                    }
                }
            } else {
                int value = op == REPLACE ? (raw == MATCH ? NEW : raw)
                    : raw >= 0 && raw < table.length ? table[raw] : -1;
                if (resident) data.setAtIndex(JAVA_INT, i, value);
                else out[i] = value;
            }
        }
        return op == COMPACT ? count : n;
    }

    private int rust(int op, boolean resident, int simd) throws Throwable {
        if (!resident) src.copyFrom(inputArray);
        int count = (int) TRANSFORM.invokeExact(src, n, palette, table.length, data,
            out.length, width, depth, op, simd);
        if (count < 0 || count > out.length) throw new AssertionError("Invalid native count " + count);
        if (!resident) MemorySegment.copy(data, 0, outputArray, 0, count * 4L);
        return count;
    }

    @FunctionalInterface
    private interface Operation {
        int run() throws Throwable;
    }

    private void reset() {
        storage.fill((byte) 0x3c);
        Arrays.fill(out, GUARD);
        cursor = 0;
    }

    private void verify(boolean resident) {
        if (resident) outputArray.copyFrom(data);
        if (storage.get(JAVA_INT, 0) != GUARD || storage.get(JAVA_INT, storage.byteSize() - 4) != GUARD
                || src.mismatch(inputArray) != -1 || palette.mismatch(MemorySegment.ofArray(table)) != -1)
            throw new AssertionError("Changed input or outer guard");
        // Heap controls leave the staging range untouched. A Rust heap
        // transfer copies only the logical output back, so check the native
        // tail separately to catch any writes beyond the returned length.
        if (!resident) {
            for (int i = words; i < out.length; ++i) {
                if (data.getAtIndex(JAVA_INT, i) != GUARD)
                    throw new AssertionError("Native output tail changed at " + i);
            }
        }
        int index = Arrays.mismatch(expected, out);
        if (index >= 0) throw new AssertionError("Wrong result for " + label + " at " + index);
    }

    private Meter.Variant variant(String name, boolean resident, Operation body) throws Throwable {
        reset();
        if (body.run() != words) throw new AssertionError("Wrong output count " + name);
        verify(resident);
        return new Meter.Variant(name, batch -> {
            long sum = 0;
            for (int i = 0; i < batch; ++i) {
                int count = body.run();
                if (count != words) throw new AssertionError("Result length changed");
                if (count == 0) continue;
                cursor = (cursor + 79) % count;
                sum += resident ? data.getAtIndex(JAVA_INT, cursor) : out[cursor];
            }
            return sum;
        });
    }

    private void compare(int op, boolean resident, boolean measure) throws Throwable {
        reference(op);
        var variants = new ArrayList<Meter.Variant>();
        variants.add(variant("jdk", resident, () -> scalar(op, resident)));
        if (!resident && VECTOR != null)
            variants.add(variant("vector", false,
                () -> (int) VECTOR.invokeExact(op, input, table, out, indices, width, depth, MATCH, NEW)));
        variants.add(variant("rust", resident, () -> rust(op, resident, 0)));
        if ((int) AVX2.invokeExact() == 1)
            variants.add(variant("avx2", resident, () -> rust(op, resident, 1)));
        if (!measure) return;
        String mode = switch (op) {
            case REPLACE -> "replace";
            case REMAP -> "remap";
            case COMPACT -> "compact";
            default -> throw new AssertionError(op);
        };
        String location = resident ? "native" : "heap";
        Meter.compareReset("states/" + location + "/" + mode + "/" + label, 1, () -> {
            verify(resident);
            reset();
        }, variants.toArray(Meter.Variant[]::new));
        verify(resident);
    }

    public static void main(String[] args) throws Throwable {
        boolean verify = args.length == 1 && args[0].equals("verify");
        System.out.println("KERNEL_AVX2 " + (int) AVX2.invokeExact());
        for (int width : new int[] {16, 17, 32, 48, 64}) {
            for (int rate : new int[] {0, 1, 50, 100}) {
                try (var arena = Arena.ofConfined()) {
                    var fixture = new Kernels(arena, width, width == 17 ? 19 : width, width == 17 ? 23 : width, rate);
                    for (boolean nativeInput : new boolean[] {false, true}) {
                        for (int op = REPLACE; op <= COMPACT; ++op) {
                            boolean measure = !verify && (args.length == 0 || Arrays.asList(args).contains(
                                width + "/" + rate));
                            fixture.compare(op, nativeInput, measure);
                        }
                    }
                }
            }
        }
        System.out.println("All section-state comparisons passed");
    }
}
