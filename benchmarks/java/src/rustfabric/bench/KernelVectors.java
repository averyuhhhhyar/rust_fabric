package rustfabric.bench;

import jdk.incubator.vector.IntVector;
import jdk.incubator.vector.VectorOperators;
import jdk.incubator.vector.VectorSpecies;

/** Optional diagnostic source. Compiled separately from the normal bridge and JDK-only baseline. */
public final class KernelVectors {
    private static final VectorSpecies<Integer> SPECIES = IntVector.SPECIES_PREFERRED;

    private KernelVectors() {}

    public static int lanes() {
        return SPECIES.length();
    }

    public static int transform(int op, int[] input, int[] palette, int[] out, int[] indices,
                                int width, int depth, int from, int to) {
        int limit = SPECIES.loopBound(input.length);
        int count = 0;
        for (int i = 0; i < limit; i += SPECIES.length()) {
            var states = IntVector.fromArray(SPECIES, input, i);
            switch (op) {
                case 0 -> states.blend(to, states.eq(from)).intoArray(out, i);
                case 1 -> {
                    var valid = states.compare(VectorOperators.GE, 0)
                        .and(states.compare(VectorOperators.LT, palette.length));
                    // The managed JDK can check the entire index vector even for a
                    // masked gather. Redirect invalid lanes to a valid index first.
                    states.blend(0, valid.not()).intoArray(indices, 0);
                    var mapped = IntVector.fromArray(SPECIES, palette, 0, indices, 0, valid);
                    mapped.blend(-1, valid.not()).intoArray(out, i);
                }
                case 2 -> {
                    long matches = states.eq(from).toLong();
                    while (matches != 0) {
                        int slot = i + Long.numberOfTrailingZeros(matches);
                        int plane = slot / width;
                        out[count++] = slot % width - 1234;
                        out[count++] = plane / depth - 63;
                        out[count++] = plane % depth + 3210;
                        out[count++] = to;
                        matches &= matches - 1;
                    }
                }
                default -> throw new AssertionError(op);
            }
        }
        for (int i = limit; i < input.length; ++i) {
            int raw = input[i];
            if (op == 0) out[i] = raw == from ? to : raw;
            else if (op == 1) out[i] = raw >= 0 && raw < palette.length ? palette[raw] : -1;
            else if (raw == from) {
                int plane = i / width;
                out[count++] = i % width - 1234;
                out[count++] = plane / depth - 63;
                out[count++] = plane % depth + 3210;
                out[count++] = to;
            }
        }
        return op == 2 ? count : input.length;
    }
}
