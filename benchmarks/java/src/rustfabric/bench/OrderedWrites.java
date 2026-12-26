package rustfabric.bench;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.nio.file.Path;
import java.util.SplittableRandom;

import static java.lang.foreign.ValueLayout.*;

/** A differential check of byte-aligned stores, overlap, faults and guard bytes. */
@SuppressWarnings("restricted")
public final class OrderedWrites {
    private static int reference(MemorySegment out, int prefix, long payload, int suffix) {
        int completed = 0;
        try {
            out.set(JAVA_INT_UNALIGNED, 0, prefix);
            ++completed;
            out.set(JAVA_LONG_UNALIGNED, 5, payload);
            ++completed;
            out.set(JAVA_INT_UNALIGNED, 11, suffix);
            ++completed;
            out.set(JAVA_INT_UNALIGNED, 2, suffix);
            ++completed;
        } catch (IndexOutOfBoundsException expected) {
            // Keep the exact prefix committed by the Java writer.
        }
        return completed;
    }

    public static void main(String[] args) throws Throwable {
        System.load(Path.of(System.getProperty("bench.library")).toAbsolutePath().toString());
        var call = Linker.nativeLinker().downcallHandle(
            SymbolLookup.loaderLookup().find("bench_ordered").orElseThrow(),
            FunctionDescriptor.of(JAVA_INT, ADDRESS, JAVA_INT, JAVA_INT, JAVA_LONG, JAVA_INT));
        var rng = new SplittableRandom(417L);
        int checked = 0;
        try (var arena = Arena.ofConfined()) {
            var expected = arena.allocate(64, 16);
            var actual = arena.allocate(64, 16);
            for (int offset = 8; offset < 24; ++offset) {
                for (int length = 0; length <= 32; ++length) {
                    expected.fill((byte) 0x5a);
                    actual.fill((byte) 0x5a);
                    int prefix = rng.nextInt(), suffix = rng.nextInt();
                    long payload = rng.nextLong();
                    int count = reference(expected.asSlice(offset, length), prefix, payload, suffix);
                    var out = actual.asSlice(offset, length);
                    int result = (int) call.invokeExact(out, length, prefix, payload, suffix);
                    long mismatch = actual.mismatch(expected);
                    if (result != count || mismatch != -1)
                        throw new AssertionError("offset=" + offset + " length=" + length
                            + " count=" + count + " result=" + result + " mismatch=" + mismatch);
                    ++checked;
                }
            }
        }
        System.out.println("Ordered mixed-width records checked " + checked);
    }
}
