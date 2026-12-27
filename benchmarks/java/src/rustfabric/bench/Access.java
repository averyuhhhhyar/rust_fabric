package rustfabric.bench;

import java.awt.Point;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.VarHandle;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.Arrays;
import java.util.SplittableRandom;

import static rustfabric.bench.Meter.Variant;

/** Access strategies on one owning thread. Class and member resolution is outside measurement. */
public final class Access {
    private static final Field X;
    private static final Method GET_X;
    private static final VarHandle FIELD;
    private static final MethodHandle METHOD, ERASED, GENERATED_METHOD, GENERATED_GET, GENERATED_SET;
    private static final Point[] POINTS = new Point[256];
    private static final int[] INPUT = new int[8192];
    private static int cursor;

    static {
        try {
            X = Point.class.getField("x");
            GET_X = Point.class.getMethod("getX");
            var lookup = MethodHandles.lookup();
            FIELD = lookup.unreflectVarHandle(X);
            METHOD = lookup.unreflect(GET_X);
            ERASED = METHOD.asType(MethodType.methodType(double.class, Object.class));
            Class<?> bridge = Class.forName(System.getProperty("bench.owner"));
            var methods = MethodHandles.privateLookupIn(bridge, lookup);
            GENERATED_METHOD = methods.findStatic(bridge, System.getProperty("bench.call"), ERASED.type());
            GENERATED_GET = methods.findStatic(bridge, System.getProperty("bench.get"),
                MethodType.methodType(int.class, Object.class));
            GENERATED_SET = methods.findStatic(bridge, System.getProperty("bench.set"),
                MethodType.methodType(void.class, Object.class, int.class));
        } catch (ReflectiveOperationException error) {
            throw new ExceptionInInitializerError(error);
        }
        var rng = new SplittableRandom(20261226L);
        Arrays.setAll(INPUT, i -> rng.nextInt());
        Arrays.setAll(POINTS, i -> new Point());
    }

    private static void reset() {
        cursor = 0;
        for (int i = 0; i < POINTS.length; ++i) POINTS[i].x = INPUT[i];
    }

    private static int advance(int n) {
        int start = cursor;
        cursor += n;
        return start;
    }

    private static Point argument(int i) { return POINTS[input(i) & 255]; }

    // A permuted destination and a different source leave stores visible to
    // subsequent operations. Never put a polymorphic callback inside the loop.
    private static Point write(int i) { return POINTS[(i * 19) & 255]; }
    private static Point read(int i) { return POINTS[(i * 19 + 37) & 255]; }
    private static int input(int i) { return INPUT[i & 8191]; }

    private static void compare(String name, Variant... variants) throws Throwable {
        int[] expected = null;
        long checksum = 0;
        for (Variant variant : variants) {
            reset();
            long value = variant.work().batch(771);
            int[] state = new int[POINTS.length];
            Arrays.setAll(state, i -> POINTS[i].x);
            if (expected == null) {
                expected = state;
                checksum = value;
            } else if (!Arrays.equals(state, expected) || checksum != value) {
                throw new AssertionError(name + " mismatch " + variant.name());
            }
        }
        Meter.compareReset("access/" + name, 256, Access::reset, variants);
    }

    private static final Variant METHOD_DIRECT = new Variant("direct", n -> {
        long sum = 0;
        for (int i = advance(n), end = i + n; i != end; ++i) sum += (long) argument(i).getX();
        return sum;
    });

    private static final Variant METHOD_PACKAGED = new Variant("packaged", n -> {
        long sum = 0;
        for (int i = advance(n), end = i + n; i != end; ++i)
            sum += (long) (double) GENERATED_METHOD.invokeExact((Object) argument(i));
        return sum;
    });

    private static final Variant FIELD_DIRECT = new Variant("direct", n -> {
        long sum = 0;
        for (int i = advance(n), end = i + n; i != end; ++i) {
            write(i).x = input(i);
            sum += read(i).x;
        }
        return sum;
    });

    private static final Variant FIELD_PACKAGED = new Variant("packaged", n -> {
        long sum = 0;
        for (int i = advance(n), end = i + n; i != end; ++i) {
            GENERATED_SET.invokeExact((Object) write(i), input(i));
            sum += (int) GENERATED_GET.invokeExact((Object) read(i));
        }
        return sum;
    });

    private static void methods() throws Throwable {
        compare("getX",
            METHOD_DIRECT,
            new Variant("reflect-cached", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i)
                    sum += (long) (double) GET_X.invoke(argument(i));
                return sum;
            }),
            new Variant("exact", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i)
                    sum += (long) (double) METHOD.invokeExact(argument(i));
                return sum;
            }),
            new Variant("invoke", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i)
                    sum += (long) (double) METHOD.invoke((Object) argument(i));
                return sum;
            }),
            new Variant("adapted-exact", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i)
                    sum += (long) (double) ERASED.invokeExact((Object) argument(i));
                return sum;
            }),
            METHOD_PACKAGED);
    }

    private static void fields() throws Throwable {
        compare("write-read",
            FIELD_DIRECT,
            new Variant("plain", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i) {
                    FIELD.set(write(i), input(i));
                    sum += (int) FIELD.get(read(i));
                }
                return sum;
            }),
            new Variant("opaque", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i) {
                    FIELD.setOpaque(write(i), input(i));
                    sum += (int) FIELD.getOpaque(read(i));
                }
                return sum;
            }),
            new Variant("publish", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i) {
                    FIELD.setRelease(write(i), input(i));
                    sum += (int) FIELD.getAcquire(read(i));
                }
                return sum;
            }),
            new Variant("volatile", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i) {
                    FIELD.setVolatile(write(i), input(i));
                    sum += (int) FIELD.getVolatile(read(i));
                }
                return sum;
            }),
            FIELD_PACKAGED);
    }

    private static void atomic() throws Throwable {
        compare("single-writer",
            new Variant("plain", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i) {
                    var point = write(i);
                    sum += point.x;
                    point.x += input(i);
                }
                return sum;
            }),
            new Variant("compare-set", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i) {
                    var point = write(i);
                    int old = (int) FIELD.getVolatile(point);
                    if (!FIELD.compareAndSet(point, old, old + input(i))) throw new AssertionError();
                    sum += old;
                }
                return sum;
            }),
            new Variant("fetch-add", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i)
                    sum += (int) FIELD.getAndAdd(write(i), input(i));
                return sum;
            }));
    }

    // One JNI entry per primitive call. The field case performs both Java
    // accesses inside that entry. These costs include the return transition.
    private static native double coordinate(Point point);
    private static native int exchange(Point write, int value, Point read);

    @SuppressWarnings("restricted")
    private static void nativeCalls(String path) throws Throwable {
        System.load(path);
        compare("roundtrip-method",
            METHOD_DIRECT,
            METHOD_PACKAGED,
            new Variant("jni-id", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i) sum += (long) coordinate(argument(i));
                return sum;
            }));
        compare("roundtrip-field",
            FIELD_DIRECT,
            FIELD_PACKAGED,
            new Variant("jni-id", n -> {
                long sum = 0;
                for (int i = advance(n), end = i + n; i != end; ++i)
                    sum += exchange(write(i), input(i), read(i));
                return sum;
            }));
    }

    public static void main(String[] args) throws Throwable {
        methods();
        fields();
        atomic();
        if (System.getProperty("bench.library") != null) nativeCalls(System.getProperty("bench.library"));
    }
}
