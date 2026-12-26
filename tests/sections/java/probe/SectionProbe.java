package probe;

import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.util.Arrays;
import java.util.BitSet;
import java.util.Random;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunkSection;

/** Run against the unmodified class files compiled with Minecraft on the classpath. */
public final class SectionProbe {
    private static final int WORDS = 6_000;

    private static void check(boolean valid) {
        if (!valid) throw new AssertionError();
    }

    private static void rejects(Class<? extends Throwable> type, Runnable test) {
        try {
            test.run();
        } catch (RuntimeException ex) {
            if (!type.isInstance(ex)) throw ex;
            return;
        }
        throw new AssertionError("Expected " + type);
    }

    private static void clips(LevelChunkSection section, MemorySegment out) {
        var rand = new Random(1964);
        for (int trial = 0; trial < 128; ++trial) {
            int x = rand.nextInt(16), y = rand.nextInt(16), z = rand.nextInt(16);
            int w = 1 + rand.nextInt(16 - x), h = 1 + rand.nextInt(16 - y), d = 1 + rand.nextInt(16 - z);
            int row = w + rand.nextInt(4), plane = d * row + rand.nextInt(7);
            int[] expected = new int[WORDS];
            Arrays.fill(expected, -1);
            out.fill((byte) -1);
            for (int j = 0; j < h; ++j)
                for (int k = 0; k < d; ++k)
                    for (int i = 0; i < w; ++i)
                        expected[3 + j * plane + k * row + i] = section.getBlockState(x + i, y + j, z + k).id();
            SectionRead.clip(section, out, 3, row, plane, x, y, z, x + w, y + h, z + d);
            check(Arrays.equals(expected, out.toArray(ValueLayout.JAVA_INT)));
        }
    }

    private static void packed(LevelChunkSection section, MemorySegment out, int count) {
        out.fill((byte) -1);
        var known = new BitSet();
        var seen = new BitSet();
        var first = new int[1 << 16];
        Arrays.fill(first, -1);
        for (int i = count - 1; i >= 0; --i)
            first[section.getBlockState(i & 15, i >> 8, i >> 4 & 15).id()] = i;
        SectionRead.Observer observer = (state, id, x, y, z) -> {
            check(!seen.get(id) && !known.get(id));
            check(state.id() == id && first[id] == (x + 32) + (z + 64) * 16 + (y - 48) * 256);
            // Reenter a disjoint slice. The outer traversal cannot depend on global scratch.
            SectionRead.clip(section, out, WORDS - 1, 1, 1, 0, 0, 0, 1, 1, 1);
            seen.set(id);
        };
        check(SectionRead.pack(section, out, 4, -2, 3, -4, known, observer) == count);
        check(known.equals(seen));
        for (int i = 0; i < count; ++i) {
            int id = section.getBlockState(i & 15, i >> 8, i >> 4 & 15).id();
            check(seen.get(id) && out.getAtIndex(ValueLayout.JAVA_INT, i + 4) == id);
        }
        check(out.getAtIndex(ValueLayout.JAVA_INT, 3) == -1);
        check(out.getAtIndex(ValueLayout.JAVA_INT, 4 + count) == -1);
        check(SectionRead.pack(section, out, 4, -2, 3, -4, known, observer) == count);
        known.clear();
        rejects(IllegalStateException.class, () -> SectionRead.pack(section, out, 4, -2, 3, -4, known,
            (s, id, x, y, z) -> { throw new IllegalStateException("abort metadata"); }));
        check(known.isEmpty());
        if (count > 1) {
            int initial = section.getBlockState(0, 0, 0).id();
            rejects(IllegalStateException.class, () -> SectionRead.pack(section, out, 4, -2, 3, -4, known,
                (s, id, x, y, z) -> {
                    if (id != initial) throw new IllegalStateException("abort partial metadata");
                }));
            check(known.cardinality() == 1 && known.get(initial));
            // No part of this frame reached the consumer. Reset its metadata
            // before retrying so the first successful ID is re-emitted too.
            known.clear();
            var expected = (BitSet) seen.clone();
            seen.clear();
            SectionRead.pack(section, out, 4, -2, 3, -4, known, observer);
            check(known.equals(expected) && seen.equals(expected));
        }
    }

    public static void main(String[] args) {
        var palette = new BlockState[] {new BlockState(0), new BlockState(20), new BlockState(65535)};
        var cells = new BlockState[4096];
        Arrays.setAll(cells, i -> palette[(i / 7 + i / 111) % palette.length]);
        var dense = new LevelChunkSection(cells);
        var single = new LevelChunkSection(palette[2]);
        MemorySegment nativeOut;
        try (var arena = Arena.ofConfined()) {
            nativeOut = arena.allocate(WORDS * 4L, 64);
            for (var out : new MemorySegment[] {nativeOut, MemorySegment.ofArray(new int[WORDS])}) {
                check(SectionRead.pack(null, out, 0, 0, 0, 0, null, null) == 0);
                clips(single, out);
                clips(dense, out);
                packed(single, out, 1);
                packed(dense, out, 4096);
                rejects(IndexOutOfBoundsException.class,
                    () -> SectionRead.pack(dense, out, Integer.MAX_VALUE, 0, 0, 0, null, null));
                rejects(IllegalArgumentException.class,
                    () -> SectionRead.clip(dense, out, 0, 16, 256, -1, 0, 0, 16, 16, 16));
                rejects(IndexOutOfBoundsException.class,
                    () -> SectionRead.clip(dense, out, 0, 16, 255, 0, 0, 0, 16, 16, 16));
                rejects(IndexOutOfBoundsException.class,
                    () -> SectionRead.clip(dense, out, 4000, 16, 256, 0, 0, 0, 16, 16, 16));
            }
        }
        rejects(IllegalStateException.class,
            () -> SectionRead.clip(single, nativeOut, 0, 1, 1, 0, 0, 0, 1, 1, 1));
    }
}
