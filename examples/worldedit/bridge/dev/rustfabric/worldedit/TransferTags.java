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
import org.enginehub.linbus.tree.LinCompoundTag;

/** Single-pass reader for the sparse, position-independent block tags in a Rust transfer. */
public final class TransferTags {
    private final ByteBuffer rows;
    private int last = -1;

    public TransferTags(byte[] bytes) throws IOException {
        this(bytes, 0);
    }

    TransferTags(byte[] bytes, int offset) throws IOException {
        this(bytes, offset, bytes == null ? 0 : bytes.length);
    }

    // The transport owns the array until finish(). Neither the returned
    // block nor its decoded NBT retains this possibly much larger frame.
    TransferTags(byte[] bytes, int offset, int end) throws IOException {
        int size = bytes == null ? 0 : bytes.length;
        if (offset < 0 || end < offset || end > size || end - offset > (4 << 20)) {
            throw new IOException("Invalid block entity transfer bounds");
        }
        rows = end == offset ? null : ByteBuffer.wrap(bytes, offset, end - offset);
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
        if (length > (1 << 20)) throw new IOException("Invalid block entity length");
        return state.toBaseBlock(LazyReference.computed(readTag(rows, length)));
    }

    // Bound the decoder before reading the compound. A malformed record
    // must not borrow bytes from the next tag to complete its payload.
    static LinCompoundTag readTag(ByteBuffer rows, int length) throws IOException {
        if (length <= 0 || length > rows.remaining()) throw new IOException("Invalid tag length");
        int start = rows.arrayOffset() + rows.position();
        var input = new DataInputStream(new ByteArrayInputStream(rows.array(), start, length));
        var root = NativeNbt.readRoot(input);
        if (input.read() != -1) throw new IOException("Trailing tag data");
        rows.position(rows.position() + length);
        return root.value();
    }

    public void finish() throws IOException {
        if (rows != null && rows.hasRemaining()) throw new IOException("Unmatched block entity data");
    }
}
