// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.util.Objects;

/** Opt-in legacy placement callbacks for callers that still wrap an extent. */
@Deprecated
public class BlockQuirkExtent extends AbstractDelegateExtent {
    private final World world;

    public BlockQuirkExtent(Extent extent, World world) {
        super(extent);
        this.world = Objects.requireNonNull(world);
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 position, B block)
            throws WorldEditException {
        var current = getExtent().getBlock(position).getBlockType();
        if (current.getMaterial().hasContainer()) {
            world.clearContainerBlockContents(position);
        } else if (current == BlockTypes.ICE) {
            world.setBlock(position, BlockTypes.AIR.getDefaultState());
        }
        return super.setBlock(position, block);
    }
}
