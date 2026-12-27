// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.block;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.World;
import java.util.Objects;

/** Apply effects to the live state at each position visited by a caller. */
public class ApplySideEffect implements RegionFunction {
    private final World world;
    private final SideEffectSet effects;

    public ApplySideEffect(World world, SideEffectSet effects) {
        this.world = Objects.requireNonNull(world);
        this.effects = Objects.requireNonNull(effects);
    }

    @Override public boolean apply(BlockVector3 position) throws WorldEditException {
        var previous = world.getBlock(position);
        world.applySideEffects(position, previous, effects);
        return true;
    }
}
