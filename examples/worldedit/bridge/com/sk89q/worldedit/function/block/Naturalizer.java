// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.block;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.LayerFunction;
import com.sk89q.worldedit.function.mask.BlockTypeMask;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.SoilLayers;
import java.util.Objects;

public class Naturalizer implements LayerFunction {
    private final EditSession edit;
    private final BlockTypeMask mask;
    private int affected;

    public Naturalizer(EditSession editSession) {
        edit = Objects.requireNonNull(editSession);
        mask = new BlockTypeMask(edit, BlockTypes.GRASS_BLOCK, BlockTypes.DIRT, BlockTypes.STONE);
    }

    public int getAffected() { return affected; }
    @Override public boolean isGround(BlockVector3 position) { return mask.test(position); }

    private static final class Profile {
        static final BlockType[] layers = lookup();

        private static BlockType[] lookup() {
            BlockType[] palette = {BlockTypes.GRASS_BLOCK, BlockTypes.DIRT, BlockTypes.STONE};
            int[] ids = new int[5];
            if (!SoilLayers.profile(ids)) throw new IllegalStateException("Invalid soil profile");
            BlockType[] types = new BlockType[ids.length];
            for (int i = 0; i < ids.length; i++) types[i] = palette[ids[i]];
            return types;
        }
    }

    @Override public boolean apply(BlockVector3 position, int depth) throws WorldEditException {
        if (!mask.test(position)) return true;
        var before = edit.getBlock(position);
        var layers = Profile.layers;
        int slot = depth >= 0 && depth < layers.length ? depth : layers.length - 1;
        var target = layers[slot].getDefaultState();
        if (!before.equalsFuzzy(target) && edit.setBlock(position, target)) affected++;
        return true;
    }
}
