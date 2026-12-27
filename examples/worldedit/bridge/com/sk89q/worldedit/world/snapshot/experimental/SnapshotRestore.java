// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.snapshot.experimental;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.regions.Region;
import dev.rustfabric.worldedit.RestorePlan;
import java.util.List;

public class SnapshotRestore {
    private final Snapshot snapshot;
    private final RestorePlan plan;

    public SnapshotRestore(Snapshot snapshot, EditSession session, Region region) {
        this.snapshot = snapshot;
        plan = new RestorePlan(session, region);
    }

    public int getChunksAffected() { return plan.size(); }

    public void restore() throws MaxChangedBlocksException {
        plan.restore(key -> snapshot.getChunk(key.toBlockVector3()), null);
    }

    public List<BlockVector2> getMissingChunks() { return plan.missing(); }
    public List<BlockVector2> getErrorChunks() { return plan.errors(); }
    public boolean hadTotalFailure() {
        return plan.missing().size() + plan.errors().size() == getChunksAffected();
    }
    public String getLastErrorMessage() { return plan.lastError(); }
}
