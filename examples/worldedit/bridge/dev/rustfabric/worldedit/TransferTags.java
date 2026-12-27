// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import java.io.ByteArrayInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.nio.ByteBuffer;

/** Single-pass reader for the sparse, position-independent block tags in a Rust transfer. */
public final class TransferTags {
    private final ByteBuffer rows;
    private int last = -1;

    public TransferTags(byte[] bytes) throws IOException {
        this(bytes, 0);
    }

    TransferTags(byte[] bytes, int offset) throws IOException {
        int size = bytes == null ? 0 : bytes.length;
        if (offset < 0 || offset > size || size - offset > (4 << 20)) {
            throw new IOException("Invalid block entity transfer bounds");
        }
        rows = size == offset ? null : ByteBuffer.wrap(bytes, offset, size - offset);
    }

    public BaseBlock block(int index, BlockState state) throws IOException {
        if (index <= last) throw new IOException("Non-increasing block row");
        last = index;
        if (rows == null || !rows.hasRemaining()) return state.toBaseBlock();
        if (rows.remaining() < 8) throw new IOException("Truncated block entity header");
        int row = rows.getInt(rows.position());
        if (row < index) throw new IOException("Invalid block entity order");
        if (row > index) return state.toBaseBlock();
        rows.getInt();
        int length = rows.getInt();
        if (length <= 0 || length > (1 << 20) || length > rows.remaining()) {
            throw new IOException("Invalid block entity length");
        }
        var input = new DataInputStream(new ByteArrayInputStream(rows.array(), rows.position(), length));
        var root = NativeNbt.readRoot(input);
        if (input.read() != -1) throw new IOException("Trailing block entity data");
        rows.position(rows.position() + length);
        return state.toBaseBlock(LazyReference.computed(root.value()));
    }

    public void finish() throws IOException {
        if (rows != null && rows.hasRemaining()) throw new IOException("Unmatched block entity data");
    }
}
