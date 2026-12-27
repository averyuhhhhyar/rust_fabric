// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.generator;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.pattern.RandomPattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockTypes;

public class FloraGenerator implements RegionFunction {
    private final EditSession session;
    private final Pattern desert = getDesertPattern();
    private final Pattern temperate = getTemperatePattern();

    public FloraGenerator(EditSession session) { this.session = session; }
    public boolean isBiomeAware() { return false; }
    public void setBiomeAware(boolean enabled) {
        if (enabled) throw new IllegalArgumentException("Cannot enable biome-aware mode; not yet implemented");
    }

    public static Pattern getDesertPattern() {
        var plants = new RandomPattern();
        plants.add(BlockTypes.DEAD_BUSH.getDefaultState(), 30);
        plants.add(BlockTypes.CACTUS.getDefaultState(), 20);
        plants.add(BlockTypes.AIR.getDefaultState(), 300);
        return plants;
    }

    @SuppressWarnings("deprecation")
    public static Pattern getTemperatePattern() {
        var plants = new RandomPattern();
        var grass = BlockTypes.SHORT_GRASS != null ? BlockTypes.SHORT_GRASS : BlockTypes.GRASS;
        plants.add(grass.getDefaultState(), 300);
        plants.add(BlockTypes.POPPY.getDefaultState(), 5);
        plants.add(BlockTypes.DANDELION.getDefaultState(), 5);
        return plants;
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        var ground = session.getBlock(point).getBlockType();
        var plants = ground == BlockTypes.GRASS_BLOCK ? temperate : ground == BlockTypes.SAND ? desert : null;
        if (plants == null) return false;
        session.setBlock(point.add(0, 1, 0), plants.applyBlock(point));
        return true;
    }
}
