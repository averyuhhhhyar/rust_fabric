package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.util.io.ForwardSeekableInputStream;
import com.sk89q.worldedit.world.storage.LegacyChunkStore;
import com.sk89q.worldedit.world.storage.McRegionReader;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.zip.GZIPOutputStream;

/** A single negative-coordinate chunk in both legacy and region storage. */
public final class SnapshotStreamChecks {
    private SnapshotStreamChecks() {}

    public static void main(String[] args) throws Exception {
        var pos = BlockVector2.at(-1, -65);
        System.out.println("RF_RESULT path " + LegacyChunkStore.getFilename(pos, "/"));
        var edge = BlockVector2.at(Integer.MIN_VALUE, Integer.MAX_VALUE);
        System.out.println("RF_RESULT edge " + LegacyChunkStore.getFilename(edge, "|"));

        // A named NBT root with one integer X = 42.
        byte[] nbt = {10, 0, 0, 3, 0, 1, 'X', 0, 0, 0, 42, 0};
        var compressed = new ByteArrayOutputStream();
        try (var gzip = new GZIPOutputStream(compressed)) {
            gzip.write(nbt);
        }
        byte[] payload = compressed.toByteArray();
        var stream = new ByteArrayInputStream(payload) {
            int closes;
            @Override public void close() throws IOException {
                closes++;
                super.close();
            }
        };
        var store = new LegacyChunkStore() {
            @Override public boolean isValid() { return true; }
            @Override protected InputStream getInputStream(String first, String second, String name) {
                assert first.equals("1r") && second.equals("1r") && name.equals("c.-1.-1t.dat");
                return stream;
            }
        };
        assert store.getChunkData(pos, null) != null;
        assert stream.closes == 1;
        System.out.println("RF_RESULT closes " + stream.closes);

        // (-1, -65) maps to the last header slot. Two sectors precede the payload.
        var region = ByteBuffer.allocate(3 * 4096);
        region.putInt(4096 - 4, (2 << 8) | 1);
        region.position(8192).putInt(1 + payload.length).put((byte) 1).put(payload);
        try (var reader = new McRegionReader(new ByteArrayInputStream(region.array()));
             var result = reader.getChunkInputStream(pos)) {
            assert reader.hasChunk(31, 31) && !reader.hasChunk(0, 0);
            byte[] actual = result.readAllBytes();
            assert Arrays.equals(nbt, actual);
            System.out.println("RF_RESULT chunk " + HexFormat.of().formatHex(actual));
        }

        try (var input = new ForwardSeekableInputStream(new ByteArrayInputStream(payload))) {
            input.seek(1);
            assert input.read() == 0x8b;
            try {
                input.seek(0);
                throw new AssertionError("Backward seek succeeded");
            } catch (IOException expected) {
                System.out.println("RF_RESULT seek " + expected.getMessage());
            }
        }
    }
}
