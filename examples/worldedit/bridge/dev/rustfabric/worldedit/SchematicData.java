// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.biome.BiomeTypes;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.Map;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinTagType;

/**
 * Resolve each palette key once against the active JVM registry. Rust owns
 * the MCEdit and Sponge grammars, offsets, data fixes and sparse framing.
 * Neither a live world handle nor a native allocation crosses the call.
 */
public final class SchematicData {
    private static final int CELLS = 1 << 20;
    private static final int LIMIT = 32 << 20;
    private static final int PALETTE = 65536;

    private SchematicData() {}

    private static final class Payload extends OutputStream {
        private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        final DataOutputStream output = new DataOutputStream(this);

        @Override public void write(int value) throws IOException {
            if (bytes.size() == LIMIT) throw new IOException("Schematic transfer too large");
            bytes.write(value);
        }

        @Override public void write(byte[] data, int offset, int length) throws IOException {
            if (length > LIMIT - bytes.size()) throw new IOException("Schematic transfer too large");
            bytes.write(data, offset, length);
        }

        byte[] convert(int format, LinCompoundTag input) throws IOException {
            var platform = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.WORLD_EDITING);
            int version = format >= 2 ? platform.getDataVersion() : 0;
            // Select one fixer per input. A plugin may replace its platform
            // during a page callback or start a nested read.
            int schema = input != null && format >= 2
                    ? input.getTag("DataVersion", LinTagType.intTag()).value() : -1;
            var fixer = input != null && (format < 2 || (schema >= 0 && schema < version))
                    ? platform.getDataFixer() : null;
            var converted = (byte[]) SchematicStreams.convert(bytes.toByteArray(), format, version, input == null, fixer);
            if (converted.length == 0) throw new IOException("Invalid or oversized schematic");
            return converted;
        }
    }

    private record Box(BlockVector3 min, int width, int layer, int size) {
        static Box between(BlockVector3 min, BlockVector3 max) throws IOException {
            int x = span(min.x(), max.x());
            int z = span(min.z(), max.z());
            int y = span(min.y(), max.y());
            long n = (long) x * z * y;
            if (n > CELLS) throw new IOException("Schematic exceeds " + CELLS + " cells");
            return new Box(min, x, x * z, (int) n);
        }

        private static int span(int a, int b) throws IOException {
            long length = (long) b - a + 1;
            if (length < 1 || length > 65535) throw new IOException("Invalid schematic dimension");
            return (int) length;
        }

        BlockVector3 point(int i) { return min.add(i % width, i / layer, i % layer / width); }
    }

    private static void vector(DataOutputStream out, BlockVector3 point) throws IOException {
        out.writeInt(point.x());
        out.writeInt(point.y());
        out.writeInt(point.z());
    }

    private static BlockVector3 vector(DataInputStream in) throws IOException {
        return BlockVector3.at(in.readInt(), in.readInt(), in.readInt());
    }

    static final class Palette {
        private final LinkedHashMap<String, Integer> keys = new LinkedHashMap<>();
        private int remaining = 4 << 20;

        int intern(String key) throws IOException {
            Integer prior = keys.get(key);
            if (prior != null) return prior;
            int slot = keys.size();
            if (slot >= PALETTE || key.isEmpty() || key.length() > 65535
                    || !StandardCharsets.US_ASCII.newEncoder().canEncode(key)) {
                throw new IOException("Invalid schematic palette");
            }
            remaining -= key.length();
            if (remaining < 0) throw new IOException("Schematic palette exceeds transfer limit");
            keys.put(key, slot);
            return slot;
        }

        void emit(DataOutputStream target, ByteBuffer slots) throws IOException {
            target.writeInt(keys.size());
            for (String key : keys.keySet()) {
                target.writeShort(key.length());
                target.writeBytes(key);
            }
            // IDs are unsigned big-endian words, exactly as read by Rust.
            // V2 stores one layer and repeats it without more biome callbacks.
            int length = slots.position();
            if (length == 0 || slots.capacity() % length != 0) throw new IOException("Invalid palette extent");
            for (int pos = 0; pos < slots.capacity(); pos += length) target.write(slots.array(), 0, length);
        }
    }

    public static void write(DataOutputStream stream, Clipboard clipboard, int format) throws IOException {
        var region = clipboard.getRegion();
        var origin = clipboard.getOrigin();
        var min = region.getMinimumPoint();
        var max = region.getMaximumPoint();
        var box = Box.between(min, max);
        var packet = new Payload();
        var out = packet.output;
        vector(out, min);
        vector(out, max);
        vector(out, origin);
        var slots = ByteBuffer.allocate(box.size * Short.BYTES);
        var blocks = new Palette();
        var records = new TransferWriter();
        for (int i = 0; i < box.size; i++) {
            var block = clipboard.getFullBlock(box.point(i));
            slots.putShort((short) blocks.intern(block.toImmutableState().getAsString()));
            records.block(i, block);
        }
        blocks.emit(out, slots);
        if (clipboard.hasBiomes()) {
            var biomes = new Palette();
            // V2 requests only the bottom layer. Preserve callback count.
            int count = format == 2 ? box.layer : box.size;
            slots.clear();
            for (int i = 0; i < count; i++) {
                slots.putShort((short) biomes.intern(clipboard.getBiome(box.point(i)).id()));
            }
            biomes.emit(out, slots);
        } else {
            out.writeInt(0);
        }
        int length = records.entities(clipboard.getEntities().isEmpty() ? java.util.List.of() : clipboard.getEntities());
        out.writeInt(length);
        records.writeTo(out);
        stream.write(packet.convert(format, null));
    }

    private static int size(DataInputStream in) throws IOException {
        int n = in.readInt();
        if (n < 0 || n > PALETTE) throw new IOException("Invalid schematic palette size");
        return n;
    }

    private static String key(DataInputStream in) throws IOException {
        int n = in.readUnsignedShort();
        if (n == 0 || n > in.available()) throw new IOException("Invalid schematic palette entry");
        return new String(in.readNBytes(n), StandardCharsets.UTF_8);
    }

    private static BlockState[] states(DataInputStream in) throws IOException {
        var context = new ParserContext();
        context.setRestricted(false);
        context.setTryLegacy(false);
        context.setPreferringWildcard(false);
        var values = new BlockState[size(in)];
        var factory = WorldEdit.getInstance().getBlockFactory();
        for (int i = 0; i < values.length; i++) {
            String name = key(in);
            try {
                values[i] = factory.parseFromInput(name, context).toImmutableState();
            } catch (InputParseException unavailable) {
                // Matches ReaderUtil for unknown registry entries.
                WorldEdit.logger.warn("Invalid BlockState in schematic palette, using air instead of {}", name);
                values[i] = BlockTypes.AIR.getDefaultState();
            }
        }
        return values;
    }

    // Keep a bounded view of the two-byte IDs in this call's input. The
    // clipboard retains canonical objects, never the frame or the view.
    static CharBuffer blockSlots(DataInputStream input, byte[] raw, int count, int palette) throws IOException {
        int remaining = input.available();
        if (count < 0 || count > remaining / Short.BYTES) throw new IOException("Truncated schematic block slots");
        int length = count * Short.BYTES;
        var cells = ByteBuffer.wrap(raw, raw.length - remaining, length).asCharBuffer();
        for (int i = 0; i < count; i++) {
            if (cells.get(i) >= palette) throw new IOException("Invalid schematic palette slot");
        }
        input.skipNBytes(length);
        return cells;
    }

    public static BlockArrayClipboard decode(LinCompoundTag tag, int format) throws IOException {
        var source = new Payload();
        var root = format == 3 ? LinCompoundTag.of(Map.of("Schematic", tag)) : tag;
        NativeNbt.writeRoot(source.output, format == 3 ? "" : "Schematic", root);
        byte[] raw = source.convert(format, tag);
        var input = new DataInputStream(new ByteArrayInputStream(raw));
        var min = vector(input);
        var max = vector(input);
        var box = Box.between(min, max);
        var copy = new BlockArrayClipboard(new CuboidRegion(min, max));
        copy.setOrigin(vector(input));
        var blocks = states(input);
        var cells = blockSlots(input, raw, box.size, blocks.length);
        var biomes = new BiomeType[size(input)];
        if (biomes.length != 0) {
            for (int i = 0; i < biomes.length; i++) biomes[i] = BiomeTypes.get(key(input));
            for (int i = 0; i < box.size; i++) {
                int slot = input.readUnsignedShort();
                if (slot >= biomes.length) throw new IOException("Invalid schematic palette slot");
                var biome = biomes[slot];
                if (biome != null) copy.setBiome(box.point(i), biome);
            }
        }
        int length = input.readInt();
        if (length < 0 || length > 4 << 20 || length > input.available()) throw new IOException("Invalid tag size");
        int start = raw.length - input.available();
        var tags = new TransferTags(raw, start, start + length);
        for (int i = 0; i < box.size; i++) copy.setBlock(box.point(i), tags.block(i, blocks[cells.get(i)]));
        tags.finish();
        ClipboardRecords.read(copy, raw, start + length);
        return copy;
    }
}
