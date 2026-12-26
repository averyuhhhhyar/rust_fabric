package rustfabric.bench;

/**
 * Check the timer floor and the allocation counter before measuring a mod.
 * Both paths publish the same primitive value through a volatile store.
 */
public final class Control {
    private Control() {}

    private static volatile byte[] published;
    private static volatile long consumed;
    private static int seed = (int) System.nanoTime();

    private static long operation(int n, boolean allocate) {
        long sum = 0;
        int value = seed;
        for (int i = 0; i < n; ++i) {
            value = value * 1664525 + 1013904223;
            byte b = (byte) (value >>> 24);
            if (allocate) {
                byte[] page = new byte[256];
                page[0] = b;
                published = page;
            } else {
                consumed = b;
            }
            sum += b;
        }
        seed = value;
        return sum;
    }

    public static void main(String[] args) throws Throwable {
        int batch = args.length == 0 ? 256 : Integer.parseInt(args[0]);
        int start = seed;
        var store = new Meter.Variant("store", n -> operation(n, false));
        var escape = new Meter.Variant("allocate", n -> operation(n, true));
        for (int i = 0; i < 2; i++) {
            seed = start;
            var path = (i + Integer.getInteger("bench.fork", 0)) % 2 == 0 ? store : escape;
            Meter.run("control", path.name(), batch, path.work());
        }
    }
}
