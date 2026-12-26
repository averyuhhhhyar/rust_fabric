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
import org.joml.Matrix4f;
import org.joml.Options;
import org.joml.Vector3f;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static rustfabric.bench.Meter.Variant;

/** Generic mutable quad packets. No game classes or rendering resources needed. */
@SuppressWarnings("restricted")
public final class Vertices {
    static {
        System.load(Path.of(System.getProperty("bench.library")).toAbsolutePath().toString());
    }

    private static final MethodHandle NATIVE = Linker.nativeLinker().downcallHandle(
        SymbolLookup.loaderLookup().find("bench_vertices").orElseThrow(),
        FunctionDescriptor.of(JAVA_INT, ADDRESS, JAVA_INT, ADDRESS, JAVA_INT, JAVA_INT, JAVA_INT, JAVA_INT));
    private static native int transfer(int[] data, int offset, ByteBuffer out, int stride, int quads,
                                       int mode, boolean region);

    private static final int MATRIX = 16, HEADER = 4;
    private static final int COPY = 0, SCALAR = 1, VECTOR = 2;
    private static final int GUARD = 0x6fcae723;
    private static final float[] BASIS = {
        0.75f, -0.5f, 0.25f, 0,
        0.25f, 1.25f, -0.125f, 0,
        -0.125f, 0.25f, 1.125f, 0,
        0.5f, -0.375f, 4, 1,
    };

    private enum Route { JAVA, JOML, JNI_ARRAY, JNI_REGION, FFM, FFM_VECTOR }

    private final int stride, quads, offset, inputWords, outputWords;
    private final int[] initial;
    private final int[] data;
    private final MemorySegment heap;
    private final MemorySegment staging;
    private final MemorySegment out;
    private final MemorySegment storage;
    private final ByteBuffer direct;
    private final Matrix4f matrix = new Matrix4f();
    private final Vector3f position = new Vector3f();
    private final boolean nativeInput, copy;
    private int state;

    private Vertices(Arena arena, int stride, int quads, int offset, boolean nativeInput, boolean copy) {
        if (stride < 8 || stride > 32 || quads < 1 || quads > 256 || offset < 0 || offset > 15)
            throw new IllegalArgumentException("Expected stride 8–32 words, 1–256 quads and offset 0–15");
        this.stride = stride;
        this.quads = quads;
        this.offset = offset;
        this.nativeInput = nativeInput;
        this.copy = copy;
        inputWords = MATRIX + quads * (HEADER + 4 * stride);
        outputWords = quads * 4 * stride;
        initial = new int[inputWords + offset + 7];
        Arrays.fill(initial, GUARD);
        populate();
        data = initial.clone();
        heap = MemorySegment.ofArray(data).asSlice(offset * 4L, inputWords * 4L);
        staging = arena.allocate(initial.length * 4L, 64).asSlice(offset * 4L, inputWords * 4L);
        storage = arena.allocate((outputWords + 2L) * 4, 64);
        out = storage.asSlice(4, outputWords * 4L);
        direct = out.asByteBuffer();
    }

    private void populate() {
        var random = new Random(7741);
        for (int i = 0; i < MATRIX; ++i) initial[offset + i] = bits(BASIS[i]);
        int i = offset + MATRIX;
        for (int q = 0; q < quads; ++q) {
            initial[i++] = random.nextInt(); // RGBA multiplier
            initial[i++] = random.nextInt() & 0x00f000f0;
            initial[i++] = bits(random.nextInt(16) / 32f);
            initial[i++] = bits(random.nextInt(16) / 32f);
            for (int v = 0; v < 4; ++v) {
                // Dyadic finite inputs give bit-exact results for both FMA policies.
                for (int k = 0; k < 3; ++k) initial[i++] = bits((random.nextInt(8192) - 4096) / 512f);
                initial[i++] = random.nextInt();
                initial[i++] = bits(random.nextInt(256) / 256f);
                initial[i++] = bits(random.nextInt(256) / 256f);
                initial[i++] = random.nextInt() & 0x00f000f0;
                for (int k = 7; k < stride; ++k)
                    initial[i++] = (v & 1) == 0 ? 0x7fc00000 | random.nextInt(65536) : 0x80000000;
            }
        }
        if (copy) {
            initial[offset + MATRIX + HEADER] = 0x7fc01234;
            initial[offset + MATRIX + HEADER + 1] = 0x80000000;
        }
    }

    private static int bits(float f) {
        return Float.floatToRawIntBits(f);
    }

    private static int word(MemorySegment packet, int index) {
        return packet.getAtIndex(JAVA_INT, index);
    }

    private static float value(MemorySegment packet, int index) {
        return Float.intBitsToFloat(word(packet, index));
    }

    private static int color(int rgba, int tint) {
        int shaded = 0;
        for (int shift = 0; shift < 32; shift += 8) {
            int product = (rgba >>> shift & 255) * (tint >>> shift & 255);
            shaded |= ((product + 127) / 255) << shift;
        }
        return shaded;
    }

    private void reset() {
        state = 9335;
        System.arraycopy(initial, 0, data, 0, initial.length);
        staging.copyFrom(heap);
        storage.setAtIndex(JAVA_INT, 0, GUARD);
        storage.setAtIndex(JAVA_INT, 1 + outputWords, GUARD);
        out.fill((byte) 0xcc);
    }

    private void java(MemorySegment src, boolean joml) {
        if (!copy) {
            matrix.set(
                value(src, 0), value(src, 1), value(src, 2), value(src, 3),
                value(src, 4), value(src, 5), value(src, 6), value(src, 7),
                value(src, 8), value(src, 9), value(src, 10), value(src, 11),
                value(src, 12), value(src, 13), value(src, 14), value(src, 15));
        }
        int base = MATRIX;
        int dst = 0;
        for (int q = 0; q < quads; ++q, base += HEADER + 4 * stride) {
            if (copy) {
                int n = 4 * stride;
                MemorySegment.copy(src, 4L * (base + HEADER), out, 4L * dst, 4L * n);
                dst += n;
                continue;
            }
            int tint = word(src, base);
            int light = word(src, base + 1);
            float du = value(src, base + 2);
            float dv = value(src, base + 3);
            for (int v = 0; v < 4; ++v, dst += stride) {
                int i = base + HEADER + v * stride;
                float x = value(src, i), y = value(src, i + 1), z = value(src, i + 2);
                if (joml) {
                    matrix.transformPosition(x, y, z, position);
                } else {
                    position.set(
                        matrix.m00() * x + (matrix.m10() * y + (matrix.m20() * z + matrix.m30())),
                        matrix.m01() * x + (matrix.m11() * y + (matrix.m21() * z + matrix.m31())),
                        matrix.m02() * x + (matrix.m12() * y + (matrix.m22() * z + matrix.m32())));
                }
                out.setAtIndex(JAVA_INT, dst, bits(position.x));
                out.setAtIndex(JAVA_INT, dst + 1, bits(position.y));
                out.setAtIndex(JAVA_INT, dst + 2, bits(position.z));
                out.setAtIndex(JAVA_INT, dst + 3, color(word(src, i + 3), tint));
                out.setAtIndex(JAVA_INT, dst + 4, bits(value(src, i + 4) * .5f + du));
                out.setAtIndex(JAVA_INT, dst + 5, bits(value(src, i + 5) * .5f + dv));
                int levels = word(src, i + 6);
                out.setAtIndex(JAVA_INT, dst + 6, (Math.max(levels >>> 16, light >>> 16) << 16)
                    | Math.max(levels & 65535, light & 65535));
                MemorySegment.copy(src, 4L * (i + 7), out, 4L * (dst + 7), 4L * (stride - 7));
            }
        }
    }

    private long batch(Route route, int count) throws Throwable {
        var src = nativeInput ? staging : heap;
        int mode = copy ? COPY : route == Route.FFM_VECTOR ? VECTOR : SCALAR;
        long check = 0;
        for (int i = 0; i < count; ++i) {
            state = 1664525 * state + 1013904223;
            int quad = (state >>> 1) % quads;
            int vertex = state >>> 30;
            int start = MATRIX + quad * (HEADER + 4 * stride);
            src.setAtIndex(JAVA_INT, start, state);
            src.setAtIndex(JAVA_INT, start + HEADER + vertex * stride + 2, bits((state >> 23) / 128f));
            int written;
            switch (route) {
                case JAVA, JOML -> {
                    java(src, route == Route.JOML);
                    written = outputWords;
                }
                case JNI_ARRAY, JNI_REGION -> written = transfer(data, offset, direct, stride,
                    quads, mode, route == Route.JNI_REGION);
                case FFM, FFM_VECTOR -> {
                    if (!nativeInput) staging.copyFrom(heap);
                    written = (int) NATIVE.invokeExact(staging, inputWords, out, outputWords, stride, quads, mode);
                }
                default -> throw new AssertionError(route);
            }
            if (written != outputWords) throw new AssertionError("Invalid output length " + written);
            check += word(out, (4 * quad + vertex) * stride + 2);
            check += word(out, (state >>> 4) % outputWords);
        }
        return check;
    }

    private void verify(Route[] routes) throws Throwable {
        var reference = new int[outputWords];
        for (Route route : routes) {
            reset();
            batch(route, 7);
            if (word(storage, 0) != GUARD || word(storage, outputWords + 1) != GUARD)
                throw new AssertionError("Destination guard changed");
            for (int i = 0; i < data.length; ++i) {
                if ((i < offset || i >= offset + inputWords) && data[i] != GUARD)
                    throw new AssertionError("Packet guard changed");
            }
            if (route == Route.JAVA) {
                if (copy) {
                    for (int q = 0; q < quads; ++q) {
                        int first = MATRIX + q * (HEADER + 4 * stride) + HEADER;
                        MemorySegment.copy(nativeInput ? staging : heap, 4L * first,
                            MemorySegment.ofArray(reference), q * stride * 16L, stride * 16L);
                    }
                } else {
                    MemorySegment.ofArray(reference).copyFrom(out);
                }
            }
            long diff = out.mismatch(MemorySegment.ofArray(reference));
            if (diff != -1) throw new AssertionError(route + " differs at byte " + diff);
        }
    }

    private void run(boolean checkOnly) throws Throwable {
        Route[] routes;
        if (nativeInput) {
            routes = copy ? new Route[] {Route.JAVA, Route.FFM}
                : new Route[] {Route.JAVA, Route.JOML, Route.FFM, Route.FFM_VECTOR};
        } else {
            routes = copy ? new Route[] {Route.JAVA, Route.JNI_ARRAY, Route.JNI_REGION, Route.FFM}
                : Route.values();
        }
        verify(routes);
        if (checkOnly) return;
        var variants = new Variant[routes.length];
        for (int i = 0; i < routes.length; ++i) {
            var route = routes[i];
            variants[i] = new Variant(route.name(), n -> batch(route, n));
        }
        String name = "quads/" + (nativeInput ? "native" : "heap") + "/" + (copy ? "copy" : "transform")
            + "/stride" + (stride * 4) + "/count" + quads + "/offset" + offset;
        Meter.compareReset(name, Math.max(1, 64 / quads), this::reset, variants);
    }

    public static void main(String[] args) throws Throwable {
        if (Options.USE_MATH_FMA != Boolean.getBoolean("joml.useMathFma"))
            throw new AssertionError("JOML option mismatch");
        System.out.println("JOML USE_MATH_FMA=" + Options.USE_MATH_FMA);
        if (args.length == 1 && args[0].equals("verify")) {
            for (int stride = 8; stride <= 32; stride++) {
                for (boolean nativeInput : new boolean[] {false, true}) {
                    for (boolean copy : new boolean[] {false, true}) {
                        for (int offset : new int[] {0, 1, 3}) {
                            try (var arena = Arena.ofConfined()) {
                                new Vertices(arena, stride, 1, offset, nativeInput, copy).run(true);
                                new Vertices(arena, stride, 256, offset, nativeInput, copy).run(true);
                            }
                        }
                    }
                }
            }
            return;
        }
        if (args.length < 4) throw new IllegalArgumentException("Expected heap|native copy|transform stride-bytes counts...");
        boolean nativeInput = switch (args[0]) {
            case "heap" -> false;
            case "native" -> true;
            default -> throw new IllegalArgumentException("Expected heap or native");
        };
        boolean copy = switch (args[1]) {
            case "copy" -> true;
            case "transform" -> false;
            default -> throw new IllegalArgumentException("Expected copy or transform");
        };
        int stride = Integer.parseInt(args[2]);
        if (stride % 4 != 0) throw new IllegalArgumentException("Stride must be a multiple of 4 bytes");
        for (int i = 3; i < args.length; ++i) {
            try (var arena = Arena.ofConfined()) {
                new Vertices(arena, stride / 4, Integer.parseInt(args[i]), 3, nativeInput, copy).run(false);
            }
        }
    }
}
