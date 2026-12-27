// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.block;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.Objects;

public class BlockReplace implements RegionFunction {
    private final Extent target;
    private final Pattern replacement;

    public BlockReplace(Extent extent, Pattern pattern) {
        target = Objects.requireNonNull(extent);
        replacement = Objects.requireNonNull(pattern);
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        return target.setBlock(point, replacement.applyBlock(point));
    }
}
