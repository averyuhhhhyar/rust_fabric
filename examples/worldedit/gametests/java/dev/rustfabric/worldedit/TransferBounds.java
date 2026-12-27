// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BlockState;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.Arrays;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Read both kinds of records from one array, then invalidate its contents. */
public final class TransferBounds {
    private TransferBounds() {}

    private interface Read { void run() throws IOException; }

    private static void reject(Read invalid) {
        try {
            invalid.run();
            throw new AssertionError("Malformed clipboard accepted");
        } catch (IOException expected) {
            // A malformed transfer must not escape as a buffer or array exception.
        }
    }

    static TransferWriter blocks(BlockState state) throws IOException {
        var root = LinCompoundTag.builder().putString("marker", "frame").build();
        var writer = new TransferWriter();
        writer.block(65_535, state.toBaseBlock(LazyReference.computed(root)));
        var prefix = writer.finish();
        var sink = new ByteArrayOutputStream();
        writer.writeTo(new DataOutputStream(sink));
        if (!Arrays.equals(prefix, sink.toByteArray())) throw new AssertionError("Tag stream changed");
        var bytes = new byte[prefix.length + 8];
        System.arraycopy(prefix, 0, bytes, 3, prefix.length);
        int end = 3 + prefix.length;
        new TransferTags(bytes, end, end).finish();
        reject(() -> new TransferTags(bytes, -1, end));
        reject(() -> new TransferTags(bytes, end, end - 1));
        reject(() -> new TransferTags(bytes, 3, Integer.MAX_VALUE));
        reject(() -> new TransferTags(bytes, 3, end - 1).block(65_535, state));
        reject(() -> new TransferTags(bytes, 3, end).finish());
        var tags = new TransferTags(bytes, 3, end);
        if (tags.block(65_534, state) != state.toBaseBlock()) throw new AssertionError("Unexpected block tag");
        var block = tags.block(65_535, state);
        tags.finish();
        Arrays.fill(bytes, (byte) 0);
        if (!root.equals(block.getNbt())) throw new AssertionError("Block retained transfer storage");
        return writer;
    }

    static void palettes() throws IOException {
        // Block ids can use the entire unsigned word. Keep both frame
        // boundaries and high bits intact, even at an odd byte offset.
        byte[] bytes = {7, 0, 0, (byte) 128, 0, -1, -1, 9};
        var input = new DataInputStream(new ByteArrayInputStream(bytes));
        input.readUnsignedByte();
        reject(() -> SchematicData.blockSlots(input, bytes, Integer.MAX_VALUE, 65536));
        reject(() -> SchematicData.blockSlots(input, bytes, 3, 65535));
        var slots = SchematicData.blockSlots(input, bytes, 3, 65536);
        if (slots.remaining() != 3 || slots.get() != 0 || slots.get() != 32768 || slots.get() != 65535
                || input.readUnsignedByte() != 9) throw new AssertionError("Invalid palette view");

        var palette = new SchematicData.Palette();
        var layer = ByteBuffer.allocate(12);
        layer.putShort((short) palette.intern("a"));
        layer.putShort((short) palette.intern("b"));
        var sink = new ByteArrayOutputStream();
        palette.emit(new DataOutputStream(sink), layer);
        var actual = new DataInputStream(new ByteArrayInputStream(sink.toByteArray()));
        if (actual.readInt() != 2 || !actual.readUTF().equals("a") || !actual.readUTF().equals("b")) {
            throw new AssertionError("Unexpected palette");
        }
        for (int i = 0; i < 6; i++) {
            if (actual.readUnsignedShort() != i % 2) throw new AssertionError("Wrong biome layer");
        }
        if (actual.read() != -1) throw new AssertionError("Trailing biome data");
    }

    public static void run(BlockState state, BlockArrayClipboard source) throws IOException {
        palettes();
        var writer = blocks(state);
        int start = writer.entities(source.getEntities());
        var bytes = writer.finish();
        var copy = new BlockArrayClipboard(source.getRegion());
        var rows = ByteBuffer.wrap(bytes);
        int length = rows.getInt(start + 32);
        reject(() -> ClipboardRecords.read(copy, bytes, bytes.length - 35));
        // The payload itself is complete. Only the declared length is short.
        rows.putInt(start + 32, length - 1);
        reject(() -> ClipboardRecords.read(copy, bytes, start));
        if (!copy.getEntities().isEmpty()) throw new AssertionError("Partial entity inserted");
        rows.putInt(start + 32, length);
        var tags = new TransferTags(bytes, 0, start);
        tags.block(65_535, state);
        tags.finish();
        ClipboardRecords.read(copy, bytes, start);
        Arrays.fill(bytes, (byte) 0);
        if (copy.getEntities().size() != 1
                || !copy.getEntities().getFirst().getState().getNbt().value().containsKey("id")) {
            throw new AssertionError("Entity retained transfer storage");
        }
        System.out.println("RF_TRANSFER_BOUNDS sparse rows, mixed frames and malformed lengths OK");
    }
}
