// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.world;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.extension.platform.Watchdog;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.List;

public class WatchdogTickingExtent extends AbstractDelegateExtent {
    private final Watchdog watchdog;
    private boolean enabled;
    private int calls;

    public WatchdogTickingExtent(Extent extent, Watchdog watchdog) {
        super(extent);
        this.watchdog = watchdog;
    }

    public boolean isEnabled() { return enabled; }
    public void setEnabled(boolean enabled) { this.enabled = enabled; }

    private void check() {
        if (enabled && ++calls == 100) {
            watchdog.tick();
            calls = 0;
        }
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 p, B block)
            throws WorldEditException {
        check();
        return super.setBlock(p, block);
    }

    @Override public boolean setBiome(BlockVector3 p, BiomeType biome) {
        check();
        return super.setBiome(p, biome);
    }

    @Override public Entity createEntity(Location location, BaseEntity entity) {
        check();
        return super.createEntity(location, entity);
    }

    @Override public BlockState getBlock(BlockVector3 p) { check(); return super.getBlock(p); }
    @Override public BaseBlock getFullBlock(BlockVector3 p) { check(); return super.getFullBlock(p); }
    @Override public BiomeType getBiome(BlockVector3 p) { check(); return super.getBiome(p); }
    @Override public List<? extends Entity> getEntities() { check(); return super.getEntities(); }

    @Override public List<? extends Entity> getEntities(Region region) {
        check();
        return super.getEntities(region);
    }
}
