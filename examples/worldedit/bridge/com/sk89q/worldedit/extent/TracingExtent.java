// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.google.common.collect.Multimaps;
import com.google.common.collect.SetMultimap;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Collections;
import java.util.EnumSet;
import java.util.Set;

/** Record each delegate's own outcome. A thrown exception marks a visit but not a false result. */
public class TracingExtent extends AbstractDelegateExtent {
    public enum Action { SET_BLOCK, SET_BIOME, CREATE_ENTITY }

    private final Set<BlockVector3> visits = Collections.newSetFromMap(BlockMap.create());
    private final SetMultimap<BlockVector3, Action> failures = Multimaps.newSetMultimap(
        BlockMap.create(), () -> EnumSet.noneOf(Action.class));

    private final Set<BlockVector3> touched = Collections.unmodifiableSet(visits);
    private final SetMultimap<BlockVector3, Action> rejected = Multimaps.unmodifiableSetMultimap(failures);

    public TracingExtent(Extent extent) { super(extent); }
    public boolean isActive() { return !visits.isEmpty(); }
    public Set<BlockVector3> getTouchedLocations() { return touched; }
    public SetMultimap<BlockVector3, Action> getFailedActions() {
        return rejected;
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 at, B state)
            throws WorldEditException {
        visits.add(at);
        boolean changed = super.setBlock(at, state);
        if (!changed) failures.put(at, Action.SET_BLOCK);
        return changed;
    }

    @Override public boolean setBiome(BlockVector3 at, BiomeType biome) {
        visits.add(at);
        boolean changed = super.setBiome(at, biome);
        if (!changed) failures.put(at, Action.SET_BIOME);
        return changed;
    }

    @Override public Entity createEntity(Location location, BaseEntity entity) {
        var at = location.toVector().toBlockPoint();
        visits.add(at);
        Entity result = super.createEntity(location, entity);
        if (result == null) failures.put(at, Action.CREATE_ENTITY);
        return result;
    }

    @Override public String toString() { return "TracingExtent{delegate=" + getExtent() + "}"; }
}
