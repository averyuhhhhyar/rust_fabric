// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.util;

import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.Objects;

public final class ChangeLimitingFilter implements RegionFunction {
    private final RegionFunction action;
    private final int limit;
    private int remaining;

    public ChangeLimitingFilter(int limit, RegionFunction action) {
        this.action = Objects.requireNonNull(action);
        if (limit < 0) throw new IllegalArgumentException("limit >= 0 required");
        this.limit = limit;
        remaining = limit;
    }

    @Override public boolean apply(BlockVector3 position) throws WorldEditException {
        // The invocation consumes capacity even if the delegate fails or returns false.
        if (remaining == 0) throw new MaxChangedBlocksException(limit);
        remaining--;
        return action.apply(position);
    }
}
