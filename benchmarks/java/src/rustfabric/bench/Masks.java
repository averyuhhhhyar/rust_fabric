package rustfabric.bench;

import it.unimi.dsi.fastutil.ints.IntOpenHashSet;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;
import java.util.BitSet;
import java.util.Random;
import org.roaringbitmap.RoaringBitmap;
import org.roaringbitmap.longlong.Roaring64Bitmap;

/** Block selection and dirty-section operations on reusable, immutable input pairs. */
public final class Masks {
    private static final int BLOCKS = 4096;
    private static volatile Object output;

    private enum Kind { WORDS, BITSET, SPARSE, ROARING, ROARING64 }
    private enum Operation { INTERSECT, UNION, MINUS, COUNT, ITERATE, WRITE }

    private final BitSet bits = new BitSet(BLOCKS);
    private final long[] words = new long[BLOCKS / Long.SIZE];
    private final IntOpenHashSet set = new IntOpenHashSet();
    private final RoaringBitmap roaring = new RoaringBitmap();
    private final Roaring64Bitmap wide = new Roaring64Bitmap();

    private Masks(String shape, Random random) {
        int shift = random.nextInt(BLOCKS);
        for (int position = 0; position < BLOCKS; ++position) {
            boolean add = switch (shape) {
                case "empty" -> false;
                case "sparse" -> random.nextInt(256) == 0;
                case "scattered" -> random.nextInt(8) == 0;
                case "half" -> random.nextBoolean();
                case "layers" -> ((position + shift) & 1023) < 512;
                case "dense" -> random.nextInt(256) != 0;
                default -> throw new IllegalArgumentException(shape);
            };
            if (!add) continue;
            words[position >>> 6] |= 1L << (position & 63);
            bits.set(position);
            set.add(position);
            roaring.add(position);
            wide.addLong(position);
        }
    }

    /** Match copy + update semantics. Inputs may be needed by another mask or undo record. */
    private Object combine(Kind type, Operation op, Masks b) {
        return switch (type) {
            case WORDS -> {
                long[] result = new long[words.length];
                for (int i = 0; i < result.length; ++i) result[i] = switch (op) {
                    case UNION -> words[i] | b.words[i];
                    case INTERSECT -> words[i] & b.words[i];
                    case MINUS -> words[i] & ~b.words[i];
                    default -> throw new AssertionError(op);
                };
                yield result;
            }
            case BITSET -> {
                BitSet result = (BitSet) bits.clone();
                switch (op) {
                    case UNION -> result.or(b.bits);
                    case INTERSECT -> result.and(b.bits);
                    case MINUS -> result.andNot(b.bits);
                    default -> throw new AssertionError(op);
                }
                yield result;
            }
            case SPARSE -> {
                IntOpenHashSet result = set.clone();
                switch (op) {
                    case UNION -> result.addAll(b.set);
                    case INTERSECT -> result.retainAll(b.set);
                    case MINUS -> result.removeAll(b.set);
                    default -> throw new AssertionError(op);
                }
                yield result;
            }
            case ROARING -> switch (op) {
                case UNION -> RoaringBitmap.or(roaring, b.roaring);
                case INTERSECT -> RoaringBitmap.and(roaring, b.roaring);
                case MINUS -> RoaringBitmap.andNot(roaring, b.roaring);
                default -> throw new AssertionError(op);
            };
            case ROARING64 -> {
                var result = wide.clone();
                switch (op) {
                    case UNION -> result.or(b.wide);
                    case INTERSECT -> result.and(b.wide);
                    case MINUS -> result.andNot(b.wide);
                    default -> throw new AssertionError(op);
                }
                yield result;
            }
        };
    }

    private static long count(Object source) {
        return switch (source) {
            case BitSet v -> v.cardinality();
            case IntOpenHashSet v -> v.size();
            case RoaringBitmap v -> v.getLongCardinality();
            case Roaring64Bitmap v -> v.getLongCardinality();
            case long[] v -> {
                int count = 0;
                for (long word : v) count += Long.bitCount(word);
                yield count;
            }
            default -> throw new AssertionError(source);
        };
    }

    private Object source(Kind kind) {
        return switch (kind) {
            case WORDS -> words;
            case BITSET -> bits;
            case SPARSE -> set;
            case ROARING -> roaring;
            case ROARING64 -> wide;
        };
    }

    private long sum(Kind kind) {
        long result = 0;
        switch (kind) {
            case WORDS -> {
                for (int i = 0; i < words.length; i++) {
                    for (long word = words[i]; word != 0; word &= word - 1)
                        result += i * 64 + Long.numberOfTrailingZeros(word);
                }
            }
            case BITSET -> {
                for (int i = bits.nextSetBit(0); i >= 0; i = bits.nextSetBit(i + 1)) result += i;
            }
            case SPARSE -> {
                for (var it = set.iterator(); it.hasNext(); ) result += it.nextInt();
            }
            case ROARING -> {
                for (var it = roaring.getIntIterator(); it.hasNext(); ) result += it.next();
            }
            case ROARING64 -> {
                for (var it = wide.getLongIterator(); it.hasNext(); ) result += it.next();
            }
        }
        return result;
    }

    private byte[] encode(Kind kind) throws IOException {
        if (kind == Kind.WORDS) {
            var out = ByteBuffer.allocate(BLOCKS / 8).order(ByteOrder.LITTLE_ENDIAN);
            out.asLongBuffer().put(words);
            return out.array();
        }
        if (kind == Kind.BITSET) return bits.toByteArray();
        if (kind == Kind.SPARSE) {
            var out = ByteBuffer.allocate(set.size() * 2).order(ByteOrder.LITTLE_ENDIAN);
            for (var it = set.iterator(); it.hasNext(); ) out.putShort((short) it.nextInt());
            return out.array();
        }
        var bytes = new ByteArrayOutputStream(512);
        try (var out = new DataOutputStream(bytes)) {
            if (kind == Kind.ROARING) roaring.serialize(out);
            else wide.serialize(out);
        }
        return bytes.toByteArray();
    }

    private static BitSet asBits(Object value) {
        BitSet result = new BitSet();
        switch (value) {
            case BitSet v -> { return v; }
            case long[] v -> { return BitSet.valueOf(v); }
            case IntOpenHashSet v -> {
                for (var it = v.iterator(); it.hasNext(); ) result.set(it.nextInt());
            }
            case RoaringBitmap v -> {
                for (var it = v.getIntIterator(); it.hasNext(); ) result.set(it.next());
            }
            case Roaring64Bitmap v -> {
                for (var it = v.getLongIterator(); it.hasNext(); ) result.set(Math.toIntExact(it.next()));
            }
            default -> throw new AssertionError(value);
        }
        return result;
    }

    private static BitSet decode(Kind kind, byte[] bytes) throws IOException {
        if (kind == Kind.WORDS || kind == Kind.BITSET) return BitSet.valueOf(bytes);
        if (kind == Kind.SPARSE) {
            var raw = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
            BitSet result = new BitSet();
            while (raw.hasRemaining()) result.set(Short.toUnsignedInt(raw.getShort()));
            return result;
        }
        try (var in = new DataInputStream(new ByteArrayInputStream(bytes))) {
            if (kind == Kind.ROARING) {
                var bitmap = new RoaringBitmap();
                bitmap.deserialize(in);
                return asBits(bitmap);
            }
            var bitmap = new Roaring64Bitmap();
            bitmap.deserialize(in);
            return asBits(bitmap);
        }
    }

    private int verify(Kind kind, Masks b) throws IOException {
        if (sum(kind) != bits.stream().sum() || count(source(kind)) != bits.cardinality())
            throw new AssertionError("Count or iteration mismatch " + kind);
        for (Operation op : new Operation[] {Operation.UNION, Operation.INTERSECT, Operation.MINUS}) {
            BitSet expected = new BitSet();
            for (int i = 0; i < BLOCKS; ++i) {
                boolean a = bits.get(i), other = b.bits.get(i);
                expected.set(i, switch (op) {
                    case UNION -> a || other;
                    case INTERSECT -> a && other;
                    case MINUS -> a && !other;
                    default -> throw new AssertionError(op);
                });
            }
            Object actual = combine(kind, op, b);
            if (!expected.equals(asBits(actual)) || count(actual) != expected.cardinality())
                throw new AssertionError(op + " mismatch " + kind);
        }
        byte[] encoded = encode(kind);
        if (!bits.equals(decode(kind, encoded))) throw new AssertionError("Wire mismatch " + kind);
        return encoded.length;
    }

    private long apply(Kind kind, Operation op, Masks b) throws IOException {
        if (op == Operation.COUNT) return count(source(kind));
        if (op == Operation.ITERATE) return sum(kind);
        if (op == Operation.WRITE) {
            // Wire lengths differ. Publish each complete byte array and return
            // the logical input cardinality, independent of its representation.
            output = encode(kind);
            return bits.cardinality();
        }
        Object result = combine(kind, op, b);
        output = result;
        return count(result);
    }

    private static void measure(String shape) throws Throwable {
        var random = new Random(814);
        var inputs = new Masks[16];
        Arrays.setAll(inputs, i -> new Masks(shape, random));
        for (Kind kind : Kind.values()) {
            long bytes = 0;
            for (int i = 0; i < inputs.length; ++i)
                bytes += inputs[i].verify(kind, inputs[(i + 1) & 15]);
            System.out.println("MASK " + shape + " " + kind + " " + (bytes / 16.0));
        }
        for (Operation op : Operation.values()) {
            var variants = new Meter.Variant[Kind.values().length];
            for (Kind kind : Kind.values()) {
                variants[kind.ordinal()] = new Meter.Variant(kind.name(), n -> {
                    long checksum = 0;
                    for (int i = 0; i < n; ++i)
                        checksum += inputs[i].apply(kind, op, inputs[(i + 1) & 15]);
                    return checksum;
                });
            }
            Meter.compare("mask/" + shape + "/" + op, inputs.length, variants);
        }
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 0) args = new String[] {"empty", "sparse", "scattered", "half", "layers", "dense"};
        for (String shape : args) measure(shape);
    }
}
