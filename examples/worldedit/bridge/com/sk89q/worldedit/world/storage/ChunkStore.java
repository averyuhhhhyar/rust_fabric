// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.chunk.Chunk;
import java.io.Closeable;
import java.io.IOException;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Read raw tags or materialized chunks from a world storage backend. */
public abstract class ChunkStore implements Closeable {
    public static final int CHUNK_SHIFTS = 4;
    public static final int CHUNK_SHIFTS_Y = 8;

    public static BlockVector3 toChunk3d(BlockVector3 position) {
        return position.shr(CHUNK_SHIFTS, CHUNK_SHIFTS_Y, CHUNK_SHIFTS);
    }

    public static BlockVector2 toChunk(BlockVector3 position) {
        return BlockVector2.at(position.x() >> CHUNK_SHIFTS, position.z() >> CHUNK_SHIFTS);
    }

    @Deprecated
    public CompoundTag getChunkTag(BlockVector2 position, World world) throws DataException, IOException {
        return new CompoundTag(getChunkData(position, world));
    }

    @NonAbstractForCompatibility(delegateName = "getChunkTag", delegateParams = {BlockVector2.class, World.class})
    public LinCompoundTag getChunkData(BlockVector2 position, World world) throws DataException, IOException {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return getChunkTag(position, world).toLinTag();
    }

    public Chunk getChunk(BlockVector2 position, World world) throws DataException, IOException {
        return ChunkStoreHelper.getChunk(getChunkData(position, world));
    }

    @Override
    public void close() throws IOException {}

    public abstract boolean isValid();
}
