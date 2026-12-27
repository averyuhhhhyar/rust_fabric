// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard;

import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.biome.BiomeTypes;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.ClipboardLink;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Detached API clipboard. Each entry retains the caller's block state and lazy NBT. */
public class BlockArrayClipboard implements Clipboard {
    private final Region region;
    private final BaseBlock[] states;
    private final int row;
    private final int layer;
    private final List<ClipboardEntity> entities = new ArrayList<>();
    private BlockVector3 origin;
    private BiomeType[] biomes;
    private long revision;
    private long entityRevision;
    // Only populated for hydrated schematic archives. One bit per cell.
    private int[] edits;

    static {
        ClipboardLink.bind(copy -> copy.states, copy -> copy.biomes,
                (copy, values) -> copy.biomes = values, copy -> copy.revision, copy -> copy.entityRevision,
                (copy, bits) -> copy.edits = bits);
    }

    public BlockArrayClipboard(Region region) {
        this.region = region.clone();
        origin = region.getMinimumPoint();
        var size = dimensions(region);
        row = size.x();
        layer = row * size.y();
        states = new BaseBlock[layer * size.z()];
    }

    private static BlockVector3 dimensions(Region region) {
        return region.getMaximumPoint().subtract(region.getMinimumPoint()).add(1, 1, 1);
    }

    private int index(BlockVector3 point) {
        var local = point.subtract(region.getMinimumPoint());
        return local.x() + row * local.y() + layer * local.z();
    }

    @Override public Region getRegion() { return region.clone(); }
    @Override public BlockVector3 getMinimumPoint() { return region.getMinimumPoint(); }
    @Override public BlockVector3 getMaximumPoint() { return region.getMaximumPoint(); }
    @Override public BlockVector3 getDimensions() { return dimensions(region); }
    @Override public BlockVector3 getOrigin() { return origin; }
    @Override public void setOrigin(BlockVector3 origin) { this.origin = origin; revision++; }

    private BaseBlock stored(BlockVector3 point) {
        return region.contains(point) ? states[index(point)] : null;
    }

    @Override public BlockState getBlock(BlockVector3 point) {
        var state = stored(point);
        return state == null ? BlockTypes.AIR.getDefaultState() : state.toImmutableState();
    }

    @Override public BaseBlock getFullBlock(BlockVector3 point) {
        var state = stored(point);
        return state == null ? BlockTypes.AIR.getDefaultState().toBaseBlock() : state;
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 point, B block) {
        if (!region.contains(point)) return false;
        int cell = index(point);
        states[cell] = block.toBaseBlock();
        if (edits != null) edits[cell >>> 5] |= 1 << (cell & 31);
        revision++;
        return true;
    }

    // Biomes cover the full bounding box even for a noncuboid selection.
    @Override public boolean hasBiomes() { return biomes != null; }

    @Override public BiomeType getBiome(BlockVector3 point) {
        if (biomes != null && point.containedWithin(getMinimumPoint(), getMaximumPoint())) {
            var biome = biomes[index(point)];
            if (biome != null) return biome;
        }
        return BiomeTypes.OCEAN;
    }

    @Override public boolean setBiome(BlockVector3 point, BiomeType biome) {
        if (!point.containedWithin(getMinimumPoint(), getMaximumPoint())) return false;
        if (biomes == null) biomes = new BiomeType[states.length];
        biomes[index(point)] = biome;
        revision++;
        return true;
    }

    @Override public List<? extends Entity> getEntities() {
        return Collections.unmodifiableList(entities);
    }

    @Override public List<? extends Entity> getEntities(Region selection) {
        var result = new ArrayList<Entity>();
        for (var entity : entities) {
            if (selection.contains(entity.getLocation().toVector().toBlockPoint())) result.add(entity);
        }
        return Collections.unmodifiableList(result);
    }

    @Override public Entity createEntity(Location location, BaseEntity entity) {
        var stored = new ClipboardEntity(location, entity);
        entities.add(stored);
        entityRevision++;
        revision++;
        return stored;
    }

    @Override public Operation commit() { return null; }

    private final class ClipboardEntity extends StoredEntity {
        ClipboardEntity(Location location, BaseEntity entity) { super(location, entity); }
        @Override public boolean remove() {
            if (!entities.remove(this)) return false;
            entityRevision++;
            revision++;
            return true;
        }
        @Override public <T> T getFacet(Class<? extends T> type) { return null; }
    }
}
