// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot.experimental;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.chunk.Chunk;
import com.sk89q.worldedit.world.storage.ChunkStoreHelper;
import java.io.Closeable;
import java.io.IOException;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Snapshot metadata, raw tags and materialized chunks. */
public interface Snapshot extends Closeable {
    SnapshotInfo getInfo();

    LinCompoundTag getChunkTag(BlockVector3 position) throws DataException, IOException;

    default Chunk getChunk(BlockVector3 position) throws DataException, IOException {
        return ChunkStoreHelper.getChunk(getChunkTag(position));
    }

    @Override
    void close() throws IOException;
}
