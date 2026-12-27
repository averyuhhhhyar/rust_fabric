package rustfabric.bench;

import java.util.SplittableRandom;
import org.openjdk.jol.info.GraphLayout;

/** Input distribution and setup shared by the generated primitive loops. */
abstract class PrimitiveCases {
    static final int SAMPLES = 4096;
    private static volatile Object sink;
    final int size;
    final String name;

    static final class Row {
        final int id;
        Row(int id) { this.id = id; }
    }

    PrimitiveCases(int size, String shape) {
        this.size = size;
        this.name = "primitive/" + size + "/" + shape;
    }

    // Preserve all packed bits including negative coordinates. Distinct x
    // values guarantee that an absent key cannot alias an inserted one.
    static long packed(int raw) {
        long x = raw - 32768;
        long y = raw % 384 - 64;
        long z = (raw * 3571) % 60001 - 30000;
        long key = ((x & 0x3ffffffL) << 38) | ((z & 0x3ffffffL) << 12) | (y & 0xfffL);
        if ((key >> 38) != x || (key << 26 >> 38) != z || (key << 52 >> 52) != y)
            throw new AssertionError("Position did not round-trip");
        return key;
    }

    static long code(Row value) {
        return value == null ? 0 : value.id;
    }

    static void retain(Object map) {
        sink = map;
    }

    int[] keys(String phase, boolean list) {
        var generate = new SplittableRandom(13573);
        var values = new int[SAMPLES];
        for (int i = 0; i < values.length; ++i) {
            int index = switch (phase) {
                case "linear" -> i % size;
                case "uniform", "missing", "mixed" -> generate.nextInt(size);
                case "hot" -> generate.nextInt(10) == 0 ? generate.nextInt(size) : generate.nextInt(32);
                default -> throw new IllegalArgumentException(phase);
            };
            boolean missing = phase.equals("missing") || (phase.equals("mixed") && i % 10 == 0);
            values[i] = list ? index : 2 * index + (missing ? 1 : 0);
        }
        return values;
    }

    void footprint(String collection, Object value) {
        var graph = GraphLayout.parseInstance(value);
        System.out.println("FOOTPRINT " + size + " " + collection + " " + graph.totalCount()
            + " " + graph.totalSize());
    }

    abstract void execute(String phase) throws Throwable;
}
