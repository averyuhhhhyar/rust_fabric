package rustfabric.bench;

import it.unimi.dsi.fastutil.ints.Int2ObjectOpenHashMap;
import java.util.BitSet;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.LongSupplier;

/** Index construction and eligible row probes in ServerCommands.applyWithEntities. */
public final class EntityRows {
    private record Entity(int id) {}
    private record Shape(String name, int count, int tags, int stop) {
        Shape(String name, int count, int tags) {
            this(name, count, tags, count);
        }
    }

    private static final List<Shape> CASES = List.of(
        new Shape("small", 125, 1), new Shape("below", 255, 1), new Shape("threshold", 256, 1),
        new Shape("quarter", 256, 64), new Shape("above", 256, 65), new Shape("dense", 4096, 4096),
        new Shape("empty", 65536, 0), new Shape("last", 65536, 1),
        new Shape("sparse", 65536, 65), new Shape("mixed", 65536, 655),
        new Shape("blocked", 65536, 655, 0), new Shape("prefix", 65536, 655, 128),
        new Shape("holes", 65536, 655), new Shape("repeated", 65536, 655));

    private final Shape shape;
    private final int[] rows, positions;
    private final Entity[] entities;
    private Entity[] expectedRows;

    private EntityRows(Shape shape) {
        this.shape = shape;
        rows = new int[shape.tags];
        entities = new Entity[shape.tags];
        // Rust encodes ascending, window-relative row numbers. Spread tags over the window.
        for (int i = 0; i < rows.length; ++i) {
            rows[i] = rows.length == 1 ? shape.count - 1 : i * (shape.count - 1) / (rows.length - 1);
            entities[i] = new Entity(i + 1);
        }
        positions = new int[shape.count];
        for (int i = 0; i < positions.length; ++i) {
            positions[i] = switch (shape.name) {
                case "holes" -> i % 3 == 0 ? -1 : i;
                case "repeated" -> 42;
                default -> i;
            };
        }
    }

    private static long consume(long sum, int row, int pos, Entity entity) {
        return entity == null ? sum + 1 : 31 * sum + ((long) row << 32) + pos + entity.id + 1;
    }

    private Map<Integer, Entity> index() {
        Map<Integer, Entity> incoming = rows.length == 0 ? Map.of() : new HashMap<>();
        for (int i = 0; i < rows.length; ++i) {
            int row = rows[i];
            if (row < 0 || row >= shape.count || incoming.containsKey(row))
                throw new IllegalArgumentException("Invalid block-entity row");
            incoming.put(row, entities[i]);
        }
        return incoming;
    }

    private long boxed() {
        var incoming = index();
        long sum = 0;
        for (int row = 0; row < shape.count; ++row) {
            if (positions[row] < 0) continue;
            var next = incoming.isEmpty() ? null : incoming.get(row);
            assert expectedRows == null || next == expectedRows[row] : row;
            sum = consume(sum, row, positions[row], next);
            if (row == shape.stop) break;
        }
        return sum;
    }

    private long gated() {
        var incoming = index();
        BitSet tagged = null;
        if (shape.count >= 256 && !incoming.isEmpty() && incoming.size() <= shape.count / 4) {
            tagged = new BitSet(shape.count);
            for (int row : incoming.keySet()) tagged.set(row);
        }
        long sum = 0;
        for (int row = 0; row < shape.count; ++row) {
            if (positions[row] < 0) continue;
            var next = incoming.isEmpty() || (tagged != null && !tagged.get(row))
                ? null : incoming.get(row);
            assert expectedRows == null || next == expectedRows[row] : row;
            sum = consume(sum, row, positions[row], next);
            // The previous tag can exceed the budget only after this row's lookup.
            if (row == shape.stop) break;
        }
        return sum;
    }

    // Keep the primitive overloads, including the duplicate check, through the entire loop.
    private long primitive() {
        var incoming = rows.length == 0 ? null : new Int2ObjectOpenHashMap<Entity>(2);
        for (int i = 0; i < rows.length; ++i) {
            int row = rows[i];
            if (row < 0 || row >= shape.count || incoming.containsKey(row))
                throw new IllegalArgumentException("Invalid block-entity row");
            incoming.put(row, entities[i]);
        }
        long sum = 0;
        for (int row = 0; row < shape.count; ++row) {
            if (positions[row] < 0) continue;
            var next = incoming == null ? null : incoming.get(row);
            assert expectedRows == null || next == expectedRows[row] : row;
            sum = consume(sum, row, positions[row], next);
            if (row == shape.stop) break;
        }
        return sum;
    }

    private long reference() {
        expectedRows = new Entity[shape.count];
        for (int i = 0; i < rows.length; ++i) expectedRows[rows[i]] = entities[i];
        long sum = 0;
        for (int row = 0; row < Math.min(shape.count, shape.stop + 1); ++row) {
            if (positions[row] >= 0) sum = consume(sum, row, positions[row], expectedRows[row]);
        }
        return sum;
    }

    private static Meter.Variant variant(String name, LongSupplier operation) {
        return new Meter.Variant(name, n -> repeat(n, operation));
    }

    private Meter.Variant[] variants() {
        return new Meter.Variant[] {
            variant("gated", this::gated),
            variant("boxed", this::boxed),
            variant("fastutil", this::primitive)
        };
    }

    private static long repeat(int n, LongSupplier operation) {
        long sum = 0;
        for (int i = 0; i < n; ++i) sum = 31 * sum + operation.getAsLong();
        return sum;
    }

    private void run(boolean measure) throws Throwable {
        int batch = Math.max(1, 4096 / shape.count);
        long oracle = reference();
        long expected = repeat(batch, () -> oracle);
        var variants = variants();
        for (var variant : variants) {
            if (variant.work().batch(batch) != expected)
                throw new AssertionError(shape + " " + variant.name());
        }
        expectedRows = null;
        if (measure) Meter.compare("entity-rows/" + shape.name, batch, variants);
    }

    private static void boundaries() throws Throwable {
        var sample = new EntityRows(new Shape("repeated", 65536, 5));
        int[] unsorted = {65535, 127, 0, 128, 255};
        System.arraycopy(unsorted, 0, sample.rows, 0, unsorted.length);
        sample.run(false);
        // A bad final tag invalidates the entire window even when the budget stops at row zero.
        var bad = new EntityRows(new Shape("invalid", 256, 2, 0));
        for (int invalid : new int[] {-1, 256, 0}) {
            bad.rows[1] = invalid;
            for (var variant : bad.variants()) {
                try {
                    variant.work().batch(1);
                    throw new AssertionError("Accepted row " + invalid + " in " + variant.name());
                } catch (IllegalArgumentException expected) {
                    if (!"Invalid block-entity row".equals(expected.getMessage())) throw expected;
                }
            }
        }
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 1 && args[0].equals("verify")) {
            for (var shape : CASES) new EntityRows(shape).run(false);
            boundaries();
            System.out.println("Verified " + CASES.size() + " windows, unsorted keys and 9 invalid inputs");
            return;
        }
        if (args.length != 2 || !args[0].equals("measure"))
            throw new IllegalArgumentException("Expected verify or measure <case>");
        var shape = CASES.stream().filter(s -> s.name.equals(args[1])).findFirst().orElseThrow();
        new EntityRows(shape).run(true);
    }
}
