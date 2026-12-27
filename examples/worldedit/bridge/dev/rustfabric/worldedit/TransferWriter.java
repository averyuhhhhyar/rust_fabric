// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.entity.EntityTypes;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.LinkedHashMap;
import java.util.List;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinStringTag;

/** Sparse ascending cell index, byte count and anonymous compound NBT. */
public final class TransferWriter {
    private static final int TAG_LIMIT = 1 << 20;
    private static final int STREAM_LIMIT = 4 << 20;
    private final ByteArrayOutputStream records = new ByteArrayOutputStream();
    private final DataOutputStream stream = new DataOutputStream(records);
    private final TagBuffer tag = new TagBuffer();
    private final DataOutputStream encoded = new DataOutputStream(tag);
    private int previous = -1;

    public void block(int index, BaseBlock value) throws IOException {
        if (index <= previous) throw new IOException("Block indexes must increase");
        previous = index;
        if (value == null || value.getNbtReference() == null) return;
        var root = value.getNbt();
        if (root == null) throw new IOException("Missing block entity payload");
        // The destination resolves its own coordinates when applying this payload.
        var fields = root.value();
        if (fields.containsKey("x") || fields.containsKey("y") || fields.containsKey("z")) {
            var detached = new LinkedHashMap<>(fields);
            detached.remove("x");
            detached.remove("y");
            detached.remove("z");
            root = LinCompoundTag.of(detached);
        }
        tag.bytes.reset();
        tag.limit = Math.min(TAG_LIMIT, STREAM_LIMIT - records.size() - 8);
        NativeNbt.writeRoot(encoded, "", root);
        stream.writeInt(index);
        stream.writeInt(tag.bytes.size());
        tag.bytes.writeTo(records);
    }

    // Append detached entities after the sparse block records. Rust revalidates
    // these as imports before any explicit request to paste entities.
    int entities(List<? extends Entity> rows) throws IOException {
        if (rows.size() > 1024) throw new IOException("Too many clipboard entities");
        int offset = records.size();
        for (var row : rows) {
            var state = row.getState();
            var location = row.getLocation();
            if (location.getClass() != Location.class || state == null || state.getType() == null) {
                throw new IOException("Unsupported clipboard entity");
            }
            var type = state.getType();
            if (type.id().equals("minecraft:player") || !type.equals(EntityTypes.get(type.id()))) {
                throw new IOException("Unsupported clipboard entity type");
            }
            var root = state.getNbt();
            if (root == null) {
                root = LinCompoundTag.builder().putString("id", type.id()).build();
            } else {
                var fields = root.value();
                if (!fields.containsKey("id")) {
                    var detached = new LinkedHashMap<>(fields);
                    detached.put("id", LinStringTag.of(type.id()));
                    root = LinCompoundTag.of(detached);
                } else if (!(fields.get("id") instanceof LinStringTag id) || !type.id().equals(id.value())) {
                    throw new IOException("Clipboard entity type mismatch");
                }
            }
            tag.bytes.reset();
            tag.limit = STREAM_LIMIT - (records.size() - offset) - 36;
            NativeNbt.writeRoot(encoded, "", root);
            stream.writeDouble(location.getX());
            stream.writeDouble(location.getY());
            stream.writeDouble(location.getZ());
            stream.writeFloat(location.getYaw());
            stream.writeFloat(location.getPitch());
            stream.writeInt(tag.bytes.size());
            tag.bytes.writeTo(records);
        }
        return offset;
    }

    // Stream into an existing payload when the receiver doesn't require a
    // standalone array. Clipboard uploads still use an owned snapshot.
    void writeTo(DataOutputStream target) throws IOException { records.writeTo(target); }

    public byte[] finish() { return records.toByteArray(); }

    private static final class TagBuffer extends OutputStream {
        private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        private int limit;

        @Override public void write(int value) throws IOException {
            if (bytes.size() >= limit) throw new IOException("NBT transfer too large");
            bytes.write(value);
        }

        @Override public void write(byte[] source, int offset, int size) throws IOException {
            if (size > limit - bytes.size()) throw new IOException("NBT transfer too large");
            bytes.write(source, offset, size);
        }
    }
}
