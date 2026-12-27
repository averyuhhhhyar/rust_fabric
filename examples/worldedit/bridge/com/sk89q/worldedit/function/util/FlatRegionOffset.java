// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.util;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.FlatRegionFunction;
import com.sk89q.worldedit.math.BlockVector2;
import java.util.Objects;

public class FlatRegionOffset implements FlatRegionFunction {
    private final FlatRegionFunction action;
    private BlockVector2 offset;

    public FlatRegionOffset(BlockVector2 offset, FlatRegionFunction action) {
        this.action = Objects.requireNonNull(action);
        this.offset = offset;
    }

    public BlockVector2 getOffset() { return offset; }
    public void setOffset(BlockVector2 offset) { this.offset = Objects.requireNonNull(offset); }

    @Override public boolean apply(BlockVector2 position) throws WorldEditException {
        return action.apply(position.add(offset));
    }
}
