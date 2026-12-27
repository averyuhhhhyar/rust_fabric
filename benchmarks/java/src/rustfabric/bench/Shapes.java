package rustfabric.bench;

import java.util.Arrays;
import java.util.SplittableRandom;
import java.util.function.IntUnaryOperator;
import java.util.function.ToLongFunction;

/** Pure registry selection only. Hot loops call each shape directly in generated source. */
final class Shapes {
    record Variant(String name, IntUnaryOperator select, ToLongFunction<int[]> batch) {}

    private static int[] queries(int[] keys, int rate) {
        var random = new SplittableRandom(260401L + keys.length * 101L + rate);
        int[] result = new int[10_000];
        for (int i = 0; i < result.length; ++i) {
            if (i < rate * 100) {
                result[i] = keys[random.nextInt(keys.length)];
            } else {
                do result[i] = random.nextInt(16384) + 1;
                while (Arrays.binarySearch(keys, result[i]) >= 0);
            }
        }
        for (int i = result.length - 1; i > 0; --i) {
            int j = random.nextInt(i + 1);
            int key = result[i];
            result[i] = result[j];
            result[j] = key;
        }
        return result;
    }

    private static int ordinal(int[] keys, int id) {
        int index = Arrays.binarySearch(keys, id);
        return index < 0 ? -1 : index;
    }

    private static void verify(Variant variant, int[] keys, int id) {
        if (variant.select.applyAsInt(id) != ordinal(keys, id))
            throw new AssertionError(variant.name + " selection at id=" + id);
    }

    static void compare(String density, int[] keys, int[] rates, Variant... variants) throws Throwable {
        for (Variant variant : variants) {
            for (int id = -1; id <= 16385; ++id) verify(variant, keys, id);
            verify(variant, keys, Integer.MIN_VALUE);
            verify(variant, keys, Integer.MAX_VALUE);
        }

        for (int rate : rates) {
            if (keys.length == 0 && rate != 0) continue;
            int[] queries = queries(keys, rate);
            long expected = 0;
            int hits = 0;
            for (int id : queries) {
                int index = ordinal(keys, id);
                if (index >= 0) ++hits;
                expected += index;
            }
            if (hits != rate * 100) throw new AssertionError("Wrong hit distribution");
            var cases = new Meter.Variant[variants.length];
            for (int i = 0; i < cases.length; ++i) {
                Variant v = variants[i];
                if (v.batch.applyAsLong(queries) != expected) throw new AssertionError(v.name);
                cases[i] = new Meter.Variant(v.name, count -> {
                    if (count != queries.length) throw new AssertionError("Unexpected query count");
                    return v.batch.applyAsLong(queries);
                });
            }
            Meter.compare("selector/" + density + "/" + keys.length + "/" + rate, queries.length, cases);
        }
    }
}
