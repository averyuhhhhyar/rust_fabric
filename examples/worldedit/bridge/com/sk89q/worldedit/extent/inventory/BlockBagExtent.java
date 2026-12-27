// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.inventory;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.HashMap;
import java.util.Map;

public class BlockBagExtent extends AbstractDelegateExtent {
    private BlockBag bag;
    private Map<BlockType, Integer> missing = new HashMap<>();

    public BlockBagExtent(Extent extent, BlockBag bag) {
        super(extent);
        this.bag = bag;
    }

    public BlockBag getBlockBag() { return bag; }
    public void setBlockBag(BlockBag bag) { this.bag = bag; }

    public Map<BlockType, Integer> popMissing() {
        var result = missing;
        missing = new HashMap<>();
        return result;
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        if (bag == null) return super.setBlock(p, block);
        var old = getExtent().getBlock(p);
        var type = block.getBlockType();
        if (!type.equals(old.getBlockType())) {
            if (!type.getMaterial().isAir()) {
                try {
                    bag.fetchPlacedBlock(block.toImmutableState());
                } catch (UnplaceableBlockException denied) {
                    return false;
                } catch (BlockBagException unavailable) {
                    missing.merge(type, 1, Integer::sum);
                    return false;
                }
            }
            if (!old.getBlockType().getMaterial().isAir()) {
                try {
                    bag.storeDroppedBlock(old);
                } catch (BlockBagException ignored) {
                    // A full inventory does not cancel a successful placement.
                }
            }
        }
        return super.setBlock(p, block);
    }
}
