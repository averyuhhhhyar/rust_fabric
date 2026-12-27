// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.DataException;
import com.sk89q.worldedit.world.chunk.Chunk;
import com.sk89q.worldedit.world.storage.ChunkStore;
import com.sk89q.worldedit.world.storage.MissingChunkException;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.apache.logging.log4j.Logger;

/** JVM callbacks and their position identities stay on the calling thread. */
public final class RestorePlan {
    @FunctionalInterface
    public interface Reader {
        Chunk open(BlockVector2 chunk) throws DataException, IOException;
    }

    private final EditSession session;
    private final List<BlockVector3> positions = new ArrayList<>();
    private final int[] links;
    private final BlockVector2[] chunks;
    private List<BlockVector2> missing;
    private List<BlockVector2> errors;
    private String lastError;

    public RestorePlan(EditSession session, Region region) {
        this.session = session;
        if (region instanceof CuboidRegion) {
            // SnapshotRestore invokes masks in X/Y/Z order, unlike the cuboid iterator.
            var min = region.getMinimumPoint();
            var max = region.getMaximumPoint();
            for (long x = min.x(); x <= max.x(); x++) {
                for (long y = min.y(); y <= max.y(); y++) {
                    for (long z = min.z(); z <= max.z(); z++) {
                        include(BlockVector3.at((int) x, (int) y, (int) z));
                    }
                }
            }
        } else {
            for (var position : region) include(position);
        }

        // One in-place native pass. Even slots become successor indices, odd
        // slots in the prefix become the heads of first-encountered chunks.
        links = new int[positions.size() * 2];
        for (int i = 0; i < positions.size(); i++) {
            var pos = positions.get(i);
            links[i * 2] = pos.x();
            links[i * 2 + 1] = pos.z();
        }
        int count = RestoreOrder.plan(links);
        if (count < 0) throw new IllegalArgumentException("Too many blocks in the operation.");
        chunks = new BlockVector2[count];
        for (int rank = 0; rank < count; rank++) {
            chunks[rank] = ChunkStore.toChunk(positions.get(links[rank * 2 + 1]));
        }
    }

    private void include(BlockVector3 pos) {
        if (session.getMask() != null && !session.getMask().test(pos)) return;
        // Match the Rust edit path's upper bound for an in-memory operation.
        if (positions.size() == 16 * 1024 * 1024) {
            throw new IllegalArgumentException("Too many blocks in the operation.");
        }
        positions.add(pos);
    }

    public int size() { return chunks.length; }
    public List<BlockVector2> missing() { return missing; }
    public List<BlockVector2> errors() { return errors; }
    public String lastError() { return lastError; }

    public void restore(Reader reader, Logger log) throws MaxChangedBlocksException {
        // The original operation replaces both lists but retains the most recent error.
        missing = new ArrayList<>();
        errors = new ArrayList<>();
        for (int rank = 0; rank < chunks.length; rank++) {
            var key = chunks[rank];
            try {
                var chunk = reader.open(key);
                for (int i = links[rank * 2 + 1]; i >= 0; i = links[i * 2]) {
                    var pos = positions.get(i);
                    try {
                        session.setBlock(pos, chunk.getBlock(pos));
                    } catch (DataException ignored) {
                        // WorldEdit skips a malformed block in an otherwise readable chunk.
                    }
                }
            } catch (MissingChunkException absent) {
                missing.add(key);
            } catch (IOException | DataException failure) {
                if (log != null) log.info("Failed to load chunk at {}", key, failure);
                errors.add(key);
                lastError = failure.getMessage();
            }
        }
    }
}
