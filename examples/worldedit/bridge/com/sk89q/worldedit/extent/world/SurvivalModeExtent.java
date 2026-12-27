// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Objects;
import org.enginehub.linbus.tree.LinCompoundTag;

public class SurvivalModeExtent extends AbstractDelegateExtent {
    private final World world;
    private boolean toolUse;
    private boolean stripNbt;

    public SurvivalModeExtent(Extent extent, World world) {
        super(extent);
        this.world = Objects.requireNonNull(world);
    }

    public boolean hasToolUse() { return toolUse; }
    public void setToolUse(boolean toolUse) { this.toolUse = toolUse; }
    public boolean hasStripNbt() { return stripNbt; }
    public void setStripNbt(boolean stripNbt) { this.stripNbt = stripNbt; }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        if (toolUse && block.getBlockType().getMaterial().isAir()) {
            world.simulateBlockMine(p);
            return true;
        }
        if (stripNbt) return super.setBlock(p, block.toBaseBlock((LinCompoundTag) null));
        return super.setBlock(p, block);
    }
}
