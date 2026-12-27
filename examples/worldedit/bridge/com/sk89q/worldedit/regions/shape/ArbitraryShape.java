// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.shape;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.block.BaseBlock;

/** Retain the material identity provided by each pattern and subclass callback. */
public abstract class ArbitraryShape {
    protected final Region extent;
    private final ShapeCache<BaseBlock> cache;

    public ArbitraryShape(Region extent) {
        this.extent = extent;
        cache = new ShapeCache<>(extent);
    }

    protected Region getExtent() { return extent; }

    protected abstract BaseBlock getMaterial(int x, int y, int z, BaseBlock defaultMaterial);

    public int generate(EditSession editSession, Pattern pattern, boolean hollow) throws MaxChangedBlocksException {
        return cache.generate(this::getExtent, hollow, null, (point, ignored) ->
                getMaterial(point.x(), point.y(), point.z(), pattern.applyBlock(point)),
                (point, block) -> editSession.setBlock(point, block));
    }
}
