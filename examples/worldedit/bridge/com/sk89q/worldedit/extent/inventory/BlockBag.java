// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.inventory;

import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.block.BlockState;

/** Inventory operations delegate to the bag owning the live storage. */
public abstract class BlockBag {
    public void storeDroppedBlock(BlockState state) throws BlockBagException {
        if (state != null && !state.getBlockType().getMaterial().isAir()) storeBlock(state);
    }

    public void fetchPlacedBlock(BlockState state) throws BlockBagException {
        if (state.getBlockType().getMaterial().isReplacedDuringPlacement()) return;
        try {
            fetchBlock(state);
        } catch (OutOfBlocksException missing) {
            if (state.getBlockType().getMaterial().isAir()) throw missing;
            // WorldEdit retries the placed state once if the first fetch was exhausted.
            fetchBlock(state);
        }
    }

    public abstract void fetchBlock(BlockState state) throws BlockBagException;

    public void storeBlock(BlockState state) throws BlockBagException {
        storeBlock(state, 1);
    }

    public abstract void storeBlock(BlockState state, int amount) throws BlockBagException;

    public boolean peekBlock(BlockState state) {
        try {
            fetchBlock(state);
            storeBlock(state);
            return true;
        } catch (BlockBagException missing) {
            return false;
        }
    }

    public abstract void flushChanges();
    public abstract void addSourcePosition(Location position);
    public abstract void addSingleSourcePosition(Location position);
}
