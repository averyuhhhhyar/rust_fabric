// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.metadata.EntityProperties;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.CombinedRegionFunction;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.RegionMaskingFilter;
import com.sk89q.worldedit.function.biome.ExtentBiomeCopy;
import com.sk89q.worldedit.function.block.ExtentBlockCopy;
import com.sk89q.worldedit.function.entity.ExtentEntityCopy;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.function.visitor.EntityVisitor;
import com.sk89q.worldedit.function.visitor.RegionVisitor;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.transform.Identity;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/** Schedule application-owned extent callbacks on the calling thread, one pass per repetition. */
public class ForwardExtentCopy implements Operation {
    private final Extent source;
    private final Region region;
    private final BlockVector3 from;
    private final Extent destination;
    private final BlockVector3 to;

    private Mask mask = Masks.alwaysTrue();
    private Transform transform = new Identity();
    private Transform current;
    private RegionFunction afterCopy;
    private int remaining = 1;
    private boolean entities = true;
    private boolean remove;
    private boolean biomes;

    private RegionVisitor blocksPass;
    private RegionVisitor biomesPass;
    private EntityVisitor entitiesPass;
    private int blockCount;
    private int biomeCount;
    private int entityCount;

    public ForwardExtentCopy(Extent source, Region region, Extent destination, BlockVector3 to) {
        this(source, region, region.getMinimumPoint(), destination, to);
    }

    public ForwardExtentCopy(Extent source, Region region, BlockVector3 from, Extent destination, BlockVector3 to) {
        this.source = Objects.requireNonNull(source);
        this.region = Objects.requireNonNull(region);
        this.from = Objects.requireNonNull(from);
        this.destination = Objects.requireNonNull(destination);
        this.to = Objects.requireNonNull(to);
    }

    public Transform getTransform() { return transform; }
    public void setTransform(Transform transform) { this.transform = Objects.requireNonNull(transform); }
    public Mask getSourceMask() { return mask; }
    public void setSourceMask(Mask mask) { this.mask = Objects.requireNonNull(mask); }
    public RegionFunction getSourceFunction() { return afterCopy; }
    public void setSourceFunction(RegionFunction function) { afterCopy = function; }
    public int getRepetitions() { return remaining; }

    public void setRepetitions(int repetitions) {
        if (repetitions < 0) throw new IllegalArgumentException("number of repetitions must be non-negative");
        remaining = repetitions;
    }

    public boolean isCopyingEntities() { return entities; }
    public void setCopyingEntities(boolean enabled) { entities = enabled; }
    public boolean isRemovingEntities() { return remove; }
    public void setRemovingEntities(boolean enabled) { remove = enabled; }
    public boolean isCopyingBiomes() { return biomes; }
    public void setCopyingBiomes(boolean enabled) { biomes = enabled; }
    public int getAffected() { return blockCount + biomeCount + entityCount; }

    // Only publish counts when the caller resumes this owner after the child operation.
    private void collect() {
        if (blocksPass != null) blockCount += blocksPass.getAffected();
        if (biomesPass != null) biomeCount += biomesPass.getAffected();
        if (entitiesPass != null) entityCount += entitiesPass.getAffected();
        blocksPass = null;
        biomesPass = null;
        entitiesPass = null;
    }

    private EntityVisitor prepareEntities() {
        var copy = new ExtentEntityCopy(from.toVector3(), destination, to.toVector3(), current);
        copy.setRemoving(remove);
        // Spawning into the source extent must not grow this repetition's input.
        var input = new ArrayList<>(source.getEntities(region));
        input.removeIf(entity -> {
            var properties = entity.getFacet(EntityProperties.class);
            return properties != null && !properties.isPasteable();
        });
        return new EntityVisitor(input.iterator(), copy);
    }

    @Override
    public Operation resume(RunContext run) throws WorldEditException {
        collect();
        if (remaining == 0) return null;
        remaining--;
        current = current == null ? transform : current.combine(transform);
        RegionFunction write = new ExtentBlockCopy(source, from, destination, to, current);
        if (afterCopy != null) write = new CombinedRegionFunction(write, afterCopy);
        blocksPass = new RegionVisitor(region, new RegionMaskingFilter(mask, write));
        if (!entities && !biomes) return new DelegateOperation(this, blocksPass);

        var queue = new OperationQueue(blocksPass);
        if (biomes) {
            RegionFunction transfer = new ExtentBiomeCopy(source, from, destination, to, current);
            // Upstream only reapplies the mask for a source-modifying operation.
            if (afterCopy != null) transfer = new RegionMaskingFilter(mask, transfer);
            biomesPass = new RegionVisitor(region, transfer);
            queue.offer(biomesPass);
        }
        if (entities) {
            entitiesPass = prepareEntities();
            queue.offer(entitiesPass);
        }
        return new DelegateOperation(this, queue);
    }

    @Override public void cancel() {}

    private static Component status(String key, int amount) {
        return TranslatableComponent.of(key, TextComponent.of(amount)).color(TextColor.LIGHT_PURPLE);
    }

    @Override public Iterable<Component> getStatusMessages() {
        return List.of(
            status("worldedit.operation.affected.block", blockCount),
            status("worldedit.operation.affected.biome", biomeCount),
            status("worldedit.operation.affected.entity", entityCount));
    }
}
