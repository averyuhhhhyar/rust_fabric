// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.generator;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockTypes;

@Deprecated
public class ForestGenerator implements RegionFunction {
    private final EditSession session;
    private final com.sk89q.worldedit.util.TreeGenerator.TreeType tree;

    public ForestGenerator(EditSession session, com.sk89q.worldedit.util.TreeGenerator.TreeType tree) {
        this.session = session;
        this.tree = tree;
    }

    @Override
    public boolean apply(BlockVector3 point) throws WorldEditException {
        var original = session.getBlock(point);
        var material = original.getBlockType().getMaterial();
        if (material.isSolid()) return tree.generate(session, point.add(0, 1, 0));
        if (!material.isReplacedDuringPlacement()) return false;

        // The generator reads the session's buffered state. Never clear a live
        // world directly if a mask or an event rejected the replacement.
        if (!session.setBlock(point, BlockTypes.AIR.getDefaultState())) return false;
        if (tree.generate(session, point)) return true;
        session.setBlock(point, original);
        return false;
    }
}
