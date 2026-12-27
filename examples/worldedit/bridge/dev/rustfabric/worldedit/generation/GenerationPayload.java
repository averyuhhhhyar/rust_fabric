// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtIo;

/** Ordered state rows followed by sparse (row, length, NBT) records. */
public final class GenerationPayload {
    private static final int MAX_TAG = 1 << 20;
    private static final int TAG_BUDGET = 4 << 20;

    private final Body body;
    private final DataOutputStream rows;
    private Sparse tags;

    public GenerationPayload(int bytes) {
        body = new Body(bytes);
        rows = new DataOutputStream(body);
    }

    public DataOutputStream rows() { return rows; }

    public void entity(int index, CompoundTag tag) throws IOException {
        if (tags == null) tags = new Sparse();
        tags.append(index, tag);
    }

    public byte[] finish() throws IOException {
        if (tags != null) tags.records.writeTo(body);
        return body.result();
    }

    // A fixed-size plan without block entities already owns its exact array.
    private static final class Body extends ByteArrayOutputStream {
        Body(int bytes) { super(bytes); }
        byte[] result() { return count == buf.length ? buf : toByteArray(); }
    }

    private static final class Sparse {
        private final ByteArrayOutputStream records = new ByteArrayOutputStream();
        private final DataOutputStream out = new DataOutputStream(records);
        private final TagBuffer buffer = new TagBuffer();
        private final DataOutputStream tagOut = new DataOutputStream(buffer);
        private int last = -1;

        void append(int index, CompoundTag tag) throws IOException {
            if (index <= last) throw new IllegalArgumentException("Invalid generated tag order");
            buffer.reset();
            NbtIo.write(tag, tagOut);
            if (records.size() > TAG_BUDGET - buffer.size() - 8) {
                throw new UnsupportedOperationException("Generated tags too large");
            }
            out.writeInt(index);
            out.writeInt(buffer.size());
            buffer.writeTo(out);
            last = index;
        }
    }

    private static final class TagBuffer extends ByteArrayOutputStream {
        @Override public void write(int b) {
            if (count == MAX_TAG) throw new UnsupportedOperationException("Oversized generated tag");
            super.write(b);
        }
        @Override public void write(byte[] bytes, int start, int length) {
            if (length > MAX_TAG - count) throw new UnsupportedOperationException("Oversized generated tag");
            super.write(bytes, start, length);
        }
    }
}
