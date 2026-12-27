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
        if (bytes != null && bytes.length > (4 << 20)) throw new IOException("Oversized block entity transfer");
        rows = bytes == null || bytes.length == 0 ? null : ByteBuffer.wrap(bytes);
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
