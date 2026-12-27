// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.util;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.Objects;

public class RegionOffset implements RegionFunction {
    private final RegionFunction action;
    private BlockVector3 offset;

    public RegionOffset(BlockVector3 offset, RegionFunction function) {
        action = Objects.requireNonNull(function);
        this.offset = offset;
    }

    public BlockVector3 getOffset() { return offset; }
    public void setOffset(BlockVector3 offset) { this.offset = Objects.requireNonNull(offset); }

    @Override public boolean apply(BlockVector3 position) throws WorldEditException {
        return action.apply(position.add(offset));
    }
}
