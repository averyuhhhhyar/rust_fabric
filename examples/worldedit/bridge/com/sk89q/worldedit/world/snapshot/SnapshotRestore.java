// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.storage.ChunkStore;
import dev.rustfabric.worldedit.RestorePlan;
import java.util.List;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

public class SnapshotRestore {
    private static final Logger LOGGER = LogManager.getLogger();
    private final EditSession session;
    private final ChunkStore chunkStore;
    private final RestorePlan plan;

    public SnapshotRestore(ChunkStore chunkStore, EditSession session, Region region) {
        this.chunkStore = chunkStore;
        this.session = session;
        plan = new RestorePlan(session, region);
    }

    public int getChunksAffected() { return plan.size(); }

    public void restore() throws MaxChangedBlocksException {
        plan.restore(key -> chunkStore.getChunk(key, session.getWorld()), LOGGER);
    }

    public List<BlockVector2> getMissingChunks() { return plan.missing(); }
    public List<BlockVector2> getErrorChunks() { return plan.errors(); }
    public boolean hadTotalFailure() {
        return plan.missing().size() + plan.errors().size() == getChunksAffected();
    }
    public String getLastErrorMessage() { return plan.lastError(); }
}
