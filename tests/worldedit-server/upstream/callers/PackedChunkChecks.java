package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.world.chunk.PackedIntArrayReader;
import java.nio.ByteBuffer;
import java.security.MessageDigest;
import java.util.HexFormat;
import java.util.Random;

/** Verify all 4096 slots at every width accepted by the reference implementation. */
public final class PackedChunkChecks {
    private PackedChunkChecks() {}

    private static String failure(Runnable action) {
        try {
            action.run();
            throw new AssertionError("Unexpected success");
        } catch (ArithmeticException | IndexOutOfBoundsException | IllegalStateException expected) {
            return expected.getClass().getSimpleName() + " " + expected.getMessage();
        }
    }

    public static void main(String[] args) throws Exception {
        var random = new Random(0x5041434b);
        var digest = MessageDigest.getInstance("SHA-256");
        var values = ByteBuffer.allocate(4096 * Integer.BYTES);
        for (int size : new int[]{64, 128, 196, 256, 342, 410, 456, 512, 586, 683, 820, 1024, 1366, 2048}) {
            long[] words = random.longs(size).toArray();
            var reader = new PackedIntArrayReader(words);
            values.clear();
            for (int i = 0; i < 4096; i++) values.putInt(reader.get(i));
            words[0] = 0;
            assert reader.get(0) == 0;
            words[0] = -1;
            System.out.println("RF_RESULT " + size + " " + reader.get(0) + " "
                + HexFormat.of().formatHex(digest.digest(values.array())));
        }
        for (int size : new int[]{0, 63, 65, 255, 819, 821, 4095, 4096, 4160}) {
            System.out.println("RF_RESULT " + size + " "
                + failure(() -> new PackedIntArrayReader(new long[size]).get(0)));
        }
        var reader = new PackedIntArrayReader(new long[256]);
        System.out.println("RF_RESULT low " + failure(() -> reader.get(-1)));
        System.out.println("RF_RESULT high " + failure(() -> reader.get(4096)));
    }
}
