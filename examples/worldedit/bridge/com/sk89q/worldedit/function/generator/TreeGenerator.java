// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.generator;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.generation.TreeType;

public final class TreeGenerator implements RegionFunction {
    private final EditSession session;
    private final TreeType type;

    public TreeGenerator(EditSession session, TreeType type) {
        this.session = session;
        this.type = type;
    }

    @Override
    public boolean apply(BlockVector3 position) throws WorldEditException {
        var start = position.add(0, 1, 0);
        for (int i = 0; i < 10; ++i) {
            if (session.getWorld().generateTree(type, session, start)) return true;
        }
        return false;
    }
}
