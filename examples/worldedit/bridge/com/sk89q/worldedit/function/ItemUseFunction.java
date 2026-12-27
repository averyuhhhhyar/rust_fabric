// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.world.World;

public final class ItemUseFunction implements RegionFunction {
    private final World world;
    private final BaseItem item;
    private final Direction face;

    public ItemUseFunction(World world, BaseItem item) { this(world, item, Direction.UP); }

    public ItemUseFunction(World world, BaseItem item, Direction face) {
        this.world = world;
        this.item = item;
        this.face = face;
    }

    @Override public boolean apply(BlockVector3 position) throws WorldEditException {
        return world.useItem(position, item, face);
    }
}
