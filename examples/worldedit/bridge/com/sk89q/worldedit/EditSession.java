// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.event.extent.EditSessionEvent;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Watchdog;
import com.sk89q.worldedit.extent.ChangeSetExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.extent.MaskingExtent;
import com.sk89q.worldedit.extent.NullExtent;
import com.sk89q.worldedit.extent.buffer.internal.BatchingExtent;
import com.sk89q.worldedit.extent.cache.LastAccessExtentCache;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.extent.inventory.BlockBagExtent;
import com.sk89q.worldedit.extent.validation.BlockChangeLimiter;
import com.sk89q.worldedit.extent.validation.DataValidatorExtent;
import com.sk89q.worldedit.extent.world.ChunkLoadingExtent;
import com.sk89q.worldedit.extent.world.SideEffectExtent;
import com.sk89q.worldedit.extent.world.SurvivalModeExtent;
import com.sk89q.worldedit.extent.world.WatchdogTickingExtent;
import com.sk89q.worldedit.function.block.BlockReplace;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.function.operation.ChangeSetExecutor;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.Operations;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.visitor.RegionVisitor;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.history.changeset.BlockOptimizedHistory;
import com.sk89q.worldedit.history.changeset.ChangeSet;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/**
 * A caller-owned chain of JVM extents. Plugins can replace the destination at
 * each stage, so writes and their callbacks stay on the caller's thread.
 */
public class EditSession implements Extent, AutoCloseable {
    public enum Stage { BEFORE_HISTORY, BEFORE_REORDER, BEFORE_CHANGE }

    protected final World world;
    private final ChangeSet changes = new BlockOptimizedHistory();
    private final List<WatchdogTickingExtent> watchdogs = new ArrayList<>(2);
    private final SideEffectExtent effects;
    private final SurvivalModeExtent survival;
    private final BlockBagExtent inventory;
    private final ChangeSetExtent history;
    private final MaskingExtent filter;
    private final BlockChangeLimiter limiter;
    private final Extent beforeChange;
    private final Extent beforeReorder;
    private final Extent beforeHistory;
    private Mask mask;

    EditSession(EventBus bus, World world, int maxBlocks, BlockBag bag, Actor actor) {
        Objects.requireNonNull(bus);
        if (maxBlocks < -1) throw new IllegalArgumentException("maxBlocks >= -1 required");
        this.world = world;
        if (world == null) {
            effects = null;
            survival = new SurvivalModeExtent(new NullExtent(), NullWorld.getInstance());
            inventory = new BlockBagExtent(survival, bag);
            history = null;
            filter = new MaskingExtent(inventory, Masks.alwaysTrue());
            limiter = new BlockChangeLimiter(filter, maxBlocks);
            beforeChange = beforeReorder = beforeHistory = limiter;
            return;
        }

        var event = new EditSessionEvent(world, actor, maxBlocks, null);
        var watchdog = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS)
            .getWatchdog();
        effects = new SideEffectExtent(world);
        survival = new SurvivalModeExtent(watch(effects, watchdog), world);
        var cache = new LastAccessExtentCache(new ChunkLoadingExtent(survival, world));
        inventory = new BlockBagExtent(cache, bag);
        var inner = wrap(bus, event, Stage.BEFORE_CHANGE, inventory);
        beforeChange = new DataValidatorExtent(inner, world);
        var middle = wrap(bus, event, Stage.BEFORE_REORDER, new BatchingExtent(inner));
        var observed = watch(middle, watchdog);
        beforeReorder = new DataValidatorExtent(observed, world);
        history = new ChangeSetExtent(observed, changes);
        filter = new MaskingExtent(history, Masks.alwaysTrue());
        limiter = new BlockChangeLimiter(filter, maxBlocks);
        beforeHistory = new DataValidatorExtent(wrap(bus, event, Stage.BEFORE_HISTORY, limiter), world);
        effects.setPostEditSimulationEnabled(true);
    }

    private Extent watch(Extent extent, Watchdog watchdog) {
        if (watchdog == null) return extent;
        var ticking = new WatchdogTickingExtent(extent, watchdog);
        watchdogs.add(ticking);
        return ticking;
    }

    private static Extent wrap(EventBus bus, EditSessionEvent template, Stage stage, Extent extent) {
        var event = template.clone(stage);
        event.setExtent(extent);
        bus.post(event);
        return event.getExtent();
    }

    public World getWorld() { return world; }
    public ChangeSet getChangeSet() { return changes; }
    public int getBlockChangeCount() { return changes.size(); }
    public int size() { return getBlockChangeCount(); }
    public int getBlockChangeLimit() { return limiter.getLimit(); }
    public void setBlockChangeLimit(int limit) { limiter.setLimit(limit); }
    public SurvivalModeExtent getSurvivalExtent() { return survival; }
    public BlockBag getBlockBag() { return inventory.getBlockBag(); }
    public void setBlockBag(BlockBag bag) { inventory.setBlockBag(bag); }
    public Map<BlockType, Integer> popMissingBlocks() { return inventory.popMissing(); }
    public Mask getMask() { return mask; }

    public void setMask(Mask mask) {
        this.mask = mask;
        filter.setMask(mask == null ? Masks.alwaysTrue() : mask);
    }

    public boolean isTrackingHistory() { return history != null && history.isEnabled(); }

    public void setTrackingHistory(boolean track) {
        if (history != null) history.setEnabled(track);
        else if (track) throw new IllegalStateException("No ChangeSetExtent is available");
    }

    public boolean isTickingWatchdog() { return watchdogs.stream().anyMatch(WatchdogTickingExtent::isEnabled); }
    public void setTickingWatchdog(boolean enabled) { watchdogs.forEach(w -> w.setEnabled(enabled)); }

    public SideEffectSet getSideEffectApplier() {
        return effects == null ? SideEffectSet.defaults() : effects.getSideEffectSet();
    }

    public void setSideEffectApplier(SideEffectSet set) {
        if (effects != null) effects.setSideEffectSet(set);
    }

    public boolean isBufferingEnabled() { return effects != null && effects.isPostEditSimulationEnabled(); }

    public void disableBuffering() {
        if (effects == null) return;
        if (effects.commitRequired()) flush();
        effects.setPostEditSimulationEnabled(false);
    }

    @Override public BlockVector3 getMinimumPoint() { return getWorld().getMinimumPoint(); }
    @Override public BlockVector3 getMaximumPoint() { return getWorld().getMaximumPoint(); }
    @Override public BlockState getBlock(BlockVector3 point) { return world.getBlock(point); }
    @Override public BaseBlock getFullBlock(BlockVector3 point) { return world.getFullBlock(point); }
    public BlockState getBlockWithBuffer(BlockVector3 point) { return beforeHistory.getBlock(point); }
    public BaseBlock getFullBlockWithBuffer(BlockVector3 point) { return beforeHistory.getFullBlock(point); }
    @Override public BiomeType getBiome(BlockVector3 point) { return beforeHistory.getBiome(point); }
    @Override public boolean setBiome(BlockVector3 point, BiomeType biome) {
        return beforeHistory.setBiome(point, biome);
    }

    @Override public List<? extends Entity> getEntities() { return beforeHistory.getEntities(); }
    @Override public List<? extends Entity> getEntities(Region region) { return beforeHistory.getEntities(region); }
    @Override public Entity createEntity(Location location, BaseEntity entity) {
        return beforeHistory.createEntity(location, entity);
    }

    public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 point, B block, Stage stage)
            throws WorldEditException {
        // The upstream switch routes these two explicit bypass stages to the
        // opposite event boundary. Raw and smart edits depend on this order.
        return switch (stage) {
            case BEFORE_HISTORY -> beforeHistory.setBlock(point, block);
            case BEFORE_CHANGE -> beforeReorder.setBlock(point, block);
            case BEFORE_REORDER -> beforeChange.setBlock(point, block);
        };
    }

    private <B extends BlockStateHolder<B>> boolean bypass(BlockVector3 point, B block, Stage stage) {
        try {
            return setBlock(point, block, stage);
        } catch (WorldEditException failure) {
            throw new RuntimeException("Unexpected exception", failure);
        }
    }

    public <B extends BlockStateHolder<B>> boolean rawSetBlock(BlockVector3 point, B block) {
        return bypass(point, block, Stage.BEFORE_CHANGE);
    }

    public <B extends BlockStateHolder<B>> boolean smartSetBlock(BlockVector3 point, B block) {
        return bypass(point, block, Stage.BEFORE_REORDER);
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 point, B block)
            throws MaxChangedBlocksException {
        try {
            return setBlock(point, block, Stage.BEFORE_HISTORY);
        } catch (MaxChangedBlocksException limit) {
            throw limit;
        } catch (WorldEditException failure) {
            throw new RuntimeException("Unexpected exception", failure);
        }
    }

    public boolean setBlock(BlockVector3 point, Pattern pattern) throws MaxChangedBlocksException {
        return setBlock(point, pattern.applyBlock(point));
    }

    public <B extends BlockStateHolder<B>> int setBlocks(Region region, B block) throws MaxChangedBlocksException {
        return setBlocks(region, (Pattern) block);
    }

    public int setBlocks(Region region, Pattern pattern) throws MaxChangedBlocksException {
        var visitor = new RegionVisitor(Objects.requireNonNull(region), new BlockReplace(this, pattern));
        Operations.completeLegacy(visitor);
        return visitor.getAffected();
    }

    public void undo(EditSession target) {
        var context = new UndoContext();
        context.setExtent(target.beforeReorder);
        Operations.completeBlindly(ChangeSetExecutor.createUndo(changes, context));
        target.flush();
    }

    public void redo(EditSession target) {
        var context = new UndoContext();
        context.setExtent(target.beforeReorder);
        Operations.completeBlindly(ChangeSetExecutor.createRedo(changes, context));
        target.flush();
    }

    @Override public Operation commit() { return beforeHistory.commit(); }
    private void flush() { Operations.completeBlindly(commit()); }
    @Deprecated public void flushSession() { flush(); }
    @Override public void close() { flush(); }
}
