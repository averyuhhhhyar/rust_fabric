// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.visitor;

import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.math.BlockVector3;

public class DownwardVisitor extends RecursiveVisitor {
    private final int surface;

    @SuppressWarnings("this-escape")
    public DownwardVisitor(Mask mask, RegionFunction function, int baseY) {
        super(mask, function);
        surface = baseY;
        nonRising(getDirections());
    }

    @Override protected boolean isVisitable(BlockVector3 from, BlockVector3 to) {
        if (from.y() != surface && to.y() - from.y() >= 0) return false;
        return super.isVisitable(from, to);
    }
}
