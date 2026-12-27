// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.history.change.BiomeChange3D;
import com.sk89q.worldedit.history.change.BlockChange;
import com.sk89q.worldedit.history.change.EntityCreate;
import com.sk89q.worldedit.history.change.EntityRemove;
import com.sk89q.worldedit.history.changeset.ChangeSet;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

public class ChangeSetExtent extends AbstractDelegateExtent {
    private final ChangeSet history;
    private boolean enabled = true;

    public ChangeSetExtent(Extent extent, ChangeSet history) { this(extent, history, true); }

    public ChangeSetExtent(Extent extent, ChangeSet history, boolean enabled) {
        super(extent);
        this.history = Objects.requireNonNull(history);
        // The upstream overload starts enabled regardless of its final argument.
    }

    public boolean isEnabled() { return enabled; }

    public void setEnabled(boolean enabled) {
        this.enabled = enabled;
        history.setRecordChanges(enabled);
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        if (enabled) history.add(new BlockChange(p, getFullBlock(p), block));
        return super.setBlock(p, block);
    }

    @Override public boolean setBiome(BlockVector3 p, BiomeType biome) {
        if (enabled) history.add(new BiomeChange3D(p, getBiome(p), biome));
        return super.setBiome(p, biome);
    }

    @Override public Entity createEntity(Location location, BaseEntity state) {
        Entity entity = super.createEntity(location, state);
        if (enabled && entity != null) history.add(new EntityCreate(location, state, entity));
        return entity;
    }

    @Override public List<? extends Entity> getEntities() { return track(super.getEntities()); }
    @Override public List<? extends Entity> getEntities(Region region) { return track(super.getEntities(region)); }

    private List<? extends Entity> track(List<? extends Entity> entities) {
        if (!enabled) return entities;
        var tracked = new ArrayList<Entity>(entities.size());
        for (var entity : entities) tracked.add(new Tracked(entity, history));
        return tracked;
    }

    private record Tracked(Entity entity, ChangeSet history) implements Entity {
        @Override public BaseEntity getState() { return entity.getState(); }
        @Override public Extent getExtent() { return entity.getExtent(); }
        @Override public Location getLocation() { return entity.getLocation(); }
        @Override public boolean setLocation(Location location) { return entity.setLocation(location); }
        @Override public <T> T getFacet(Class<? extends T> type) { return entity.getFacet(type); }

        @Override public boolean remove() {
            var location = entity.getLocation();
            var state = entity.getState();
            boolean removed = entity.remove();
            if (removed && state != null) history.add(new EntityRemove(location, state));
            return removed;
        }
    }
}
