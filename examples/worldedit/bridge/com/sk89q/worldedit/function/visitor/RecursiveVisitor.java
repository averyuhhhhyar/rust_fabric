// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.visitor;

import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.Objects;

public class RecursiveVisitor extends BreadthFirstSearch {
    private final Mask target;

    public RecursiveVisitor(Mask mask, RegionFunction function) {
        super(function);
        target = Objects.requireNonNull(mask);
    }

    @Override protected boolean isVisitable(BlockVector3 from, BlockVector3 to) {
        return target.test(to);
    }
}
