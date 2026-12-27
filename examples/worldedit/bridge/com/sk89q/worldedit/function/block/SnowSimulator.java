// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.block;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.LayerFunction;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.WeatherColumns;

/** Binds the shared layer transitions to caller-provided materials and placement checks. */
public class SnowSimulator implements LayerFunction {
    private final BlockState ice = BlockTypes.ICE.getDefaultState();
    private final BlockState snow = BlockTypes.SNOW.getDefaultState();
    private final BlockState full = BlockTypes.SNOW_BLOCK.getDefaultState();
    private final Property<Integer> layers = BlockTypes.SNOW.getProperty("layers");
    private final Property<Integer> level = BlockTypes.WATER.getProperty("level");
    private final Extent target;
    private final World world;
    private final boolean stack;
    private int changed;

    public SnowSimulator(Extent extent, boolean stack) {
        if (extent instanceof World direct) {
            world = direct;
        } else if (extent instanceof EditSession edit && edit.getWorld() != null) {
            world = edit.getWorld();
        } else {
            throw new IllegalArgumentException("extent must be a world or EditSession with a world");
        }
        target = extent;
        this.stack = stack;
    }

    public int getAffected() { return changed; }

    @Override public boolean isGround(BlockVector3 position) {
        var type = target.getBlock(position).getBlockType();
        if (type.getMaterial().isAir() || (stack && type == BlockTypes.SNOW)) return false;
        return type == BlockTypes.WATER || type.getMaterial().isSolid();
    }

    private static final class Steps {
        static final int[] VANILLA = read(1, 8);

        static int[] read(int first, int count) {
            int[] result = new int[2 * count];
            if (!WeatherColumns.layers(result, first)) throw new IllegalStateException("Invalid snow levels");
            return result;
        }
    }

    private BlockState higher(BlockState above) {
        int current = above.getState(layers);
        boolean canonical = current >= 1 && current <= 8;
        int[] steps = canonical ? Steps.VANILLA : Steps.read(current, 1);
        int i = canonical ? (current - 1) * 2 : 0;
        // A custom property can supply a different list of legal levels.
        return layers.values().contains(steps[i + 1]) ? above.with(layers, steps[i]) : full;
    }

    @Override public boolean apply(BlockVector3 position, int depth) throws WorldEditException {
        if (depth > 0) return false;
        var ground = target.getBlock(position);
        if (ground.getBlockType() == BlockTypes.WATER) {
            if (ground.getState(level) == 0 && target.setBlock(position, ice)) changed++;
            return false;
        }
        if (position.y() == target.getMaximumPoint().y()) return false;
        var point = position.add(0, 1, 0);
        var above = target.getBlock(point);
        boolean piling = stack && above.getBlockType() == BlockTypes.SNOW;
        if (!above.getBlockType().getMaterial().isAir() && !piling) return false;
        if (!piling && !world.canPlaceAt(point, snow)) return false;
        if (target.setBlock(point, piling ? higher(above) : snow)) changed++;
        return false;
    }
}
