package dev.example.adapters;

public class Probe {
    static { NativeBridge.ensureLoaded(); }
    private final int bias;
    Probe(int bias) { this.bias = bias; }
    private static native int[] run(Probe receiver, Object array, int offset, int value);
    private static native void regions(Object input);
    private static native void typed(int[] input, int offset);
    private static int triple(int x) {
        if (x == -1) throw new IllegalArgumentException("recover");
        if (x == -2) throw new ArithmeticException("propagate");
        return 3 * x;
    }
    int add(int x) { return bias + x; }

    private static void expect(Class<? extends Throwable> type, Runnable operation) {
        try { operation.run(); }
        catch (Throwable error) {
            if (error.getClass() == type) return;
            throw new AssertionError(error);
        }
        throw new AssertionError("Expected " + type);
    }

    public static void main(String[] args) throws Exception {
        var start = new java.util.concurrent.CyclicBarrier(8);
        try (var pool = java.util.concurrent.Executors.newFixedThreadPool(8)) {
            var tasks = new java.util.ArrayList<java.util.concurrent.Future<?>>();
            for (int i = 0; i < 8; ++i) {
                int bias = i;
                tasks.add(pool.submit(() -> {
                    Probe receiver = new Probe(bias) {
                        @Override int add(int ignored) { throw new AssertionError("virtual lookup"); }
                    };
                    start.await();
                    for (int n = 0; n < 1024; ++n) {
                        var backing = new int[]{30, 10, 20, 40};
                        boolean instance = (n & 1) == 0;
                        int d = instance ? bias + n : 3 * n;
                        int[] pair = run(instance ? receiver : null, backing, 1, n);
                        if (!java.util.Arrays.equals(pair,new int[]{10+d,20-d})
                                || !java.util.Arrays.equals(backing,new int[]{30,10+d,20-d,40})) {
                            throw new AssertionError("Region or call site corruption");
                        }
                        typed(backing, 1);
                        if (!java.util.Arrays.equals(backing,new int[]{30,20-d,10+d,40})) {
                            throw new AssertionError("Typed array swap failed");
                        }
                    }
                    return null;
                }));
            }
            for (var task : tasks) task.get();
        }
        int[] ints = new int[2];
        expect(NullPointerException.class, () -> typed(null, 0));
        expect(IllegalArgumentException.class, () -> typed(ints, Integer.MIN_VALUE));
        expect(ArrayIndexOutOfBoundsException.class, () -> typed(ints, -1));
        expect(ArrayIndexOutOfBoundsException.class, () -> typed(ints, 1));
        expect(IllegalArgumentException.class, () -> run(null,null,0,1));
        expect(IllegalArgumentException.class, () -> run(null,new float[3],0,1));
        expect(ArrayIndexOutOfBoundsException.class, () -> run(null,ints,-1,1));
        expect(ArrayIndexOutOfBoundsException.class, () -> run(null,ints,1,1));
        expect(ArrayIndexOutOfBoundsException.class, () -> run(null,ints,Integer.MAX_VALUE,1));
        expect(ArithmeticException.class, () -> run(null,ints,0,-2));
        if (run(null,ints,0,-1)[0] != -1) throw new AssertionError("catch failed");
        expect(RuntimeException.class, () -> regions(null));
        expect(IllegalArgumentException.class, () -> regions(ints));
        expect(ArrayIndexOutOfBoundsException.class, () -> regions(new byte[0]));
        byte[] result = new byte[1];
        regions(result);
        if (result[0] != 42) throw new AssertionError("recovery failed");
        System.out.println("8192 concurrent calls and region checks passed");
    }
}
