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
import com.sk89q.worldedit.extent.InputExtent;
import com.sk89q.worldedit.extent.MaskingExtent;
import com.sk89q.worldedit.extent.NullExtent;
import com.sk89q.worldedit.extent.buffer.ForgetfulExtentBuffer;
import com.sk89q.worldedit.extent.buffer.internal.BatchingExtent;
import com.sk89q.worldedit.extent.cache.LastAccessExtentCache;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.extent.inventory.BlockBagExtent;
import com.sk89q.worldedit.extent.reorder.ChunkBatchingExtent;
import com.sk89q.worldedit.extent.reorder.MultiStageReorder;
import com.sk89q.worldedit.extent.validation.BlockChangeLimiter;
import com.sk89q.worldedit.extent.validation.DataValidatorExtent;
import com.sk89q.worldedit.extent.world.ChunkLoadingExtent;
import com.sk89q.worldedit.extent.world.SideEffectExtent;
import com.sk89q.worldedit.extent.world.SurvivalModeExtent;
import com.sk89q.worldedit.extent.world.WatchdogTickingExtent;
import com.sk89q.worldedit.function.GroundFunction;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.RegionMaskingFilter;
import com.sk89q.worldedit.function.biome.BiomeReplace;
import com.sk89q.worldedit.function.block.BlockDistributionCounter;
import com.sk89q.worldedit.function.block.BlockReplace;
import com.sk89q.worldedit.function.block.Counter;
import com.sk89q.worldedit.function.block.Naturalizer;
import com.sk89q.worldedit.function.block.SnowSimulator;
import com.sk89q.worldedit.function.mask.BlockMask;
import com.sk89q.worldedit.function.mask.BlockStateMask;
import com.sk89q.worldedit.function.mask.BlockTypeMask;
import com.sk89q.worldedit.function.mask.BoundedHeightMask;
import com.sk89q.worldedit.function.mask.ExistingBlockMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.MaskIntersection;
import com.sk89q.worldedit.function.mask.MaskUnion;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.function.mask.NoiseFilter2D;
import com.sk89q.worldedit.function.mask.RegionMask;
import com.sk89q.worldedit.function.operation.ChangeSetExecutor;
import com.sk89q.worldedit.function.operation.ForwardExtentCopy;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.OperationQueue;
import com.sk89q.worldedit.function.operation.Operations;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.pattern.WaterloggedRemover;
import com.sk89q.worldedit.function.util.RegionOffset;
import com.sk89q.worldedit.function.visitor.DownwardVisitor;
import com.sk89q.worldedit.function.visitor.LayerVisitor;
import com.sk89q.worldedit.function.visitor.NonRisingVisitor;
import com.sk89q.worldedit.function.visitor.RecursiveVisitor;
import com.sk89q.worldedit.function.visitor.RegionVisitor;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.history.changeset.BlockOptimizedHistory;
import com.sk89q.worldedit.history.changeset.ChangeSet;
import com.sk89q.worldedit.internal.expression.Expression;
import com.sk89q.worldedit.internal.expression.ExpressionException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector2;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.noise.RandomNoise;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.math.transform.ScaleAndTranslateTransform;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.regions.CylinderRegion;
import com.sk89q.worldedit.regions.EllipsoidRegion;
import com.sk89q.worldedit.regions.FlatRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.Regions;
import com.sk89q.worldedit.regions.RegionOperationException;
import com.sk89q.worldedit.regions.shape.RegionShape;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.Countable;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.TreeGenerator;
import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.generation.TreeType;
import dev.rustfabric.worldedit.EditGeometry;
import dev.rustfabric.worldedit.EditPaths;
import dev.rustfabric.worldedit.FloodTraversal;
import dev.rustfabric.worldedit.HollowRegion;
import dev.rustfabric.worldedit.MorphBlocks;
import dev.rustfabric.worldedit.ShapePages;
import dev.rustfabric.worldedit.WeatherColumns;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

/**
 * A caller-owned chain of JVM extents. Plugins can replace the destination at
 * each stage, so writes and their callbacks stay on the caller's thread.
 */
public class EditSession implements Extent, AutoCloseable {
    public enum Stage { BEFORE_HISTORY, BEFORE_REORDER, BEFORE_CHANGE }

    @Deprecated
    public enum ReorderMode {
        MULTI_STAGE("multi"), FAST("fast"), NONE("none");

        private final String displayName;

        ReorderMode(String displayName) { this.displayName = displayName; }
        public String getDisplayName() { return displayName; }
    }

    @SuppressWarnings("deprecation")
    private final MultiStageReorder reorder;
    private ReorderMode reorderMode = ReorderMode.FAST;
    protected final World world;
    private final ChangeSet changes;
    private final List<WatchdogTickingExtent> watchdogs = new ArrayList<>(2);
    private final BatchingExtent batch;
    private final ChunkBatchingExtent chunks;
    private final SideEffectExtent effects;
    private final SurvivalModeExtent survival;
    private final BlockBagExtent inventory;
    private final ChangeSetExtent history;
    private final MaskingExtent filter;
    private final BlockChangeLimiter limiter;
    private final EditTrace trace;
    private final Extent beforeChange;
    private final Extent beforeReorder;
    private final Extent beforeHistory;
    private Mask mask;

    EditSession(EventBus bus, World world, int maxBlocks, BlockBag bag, Actor actor, boolean tracing) {
        this(bus, world, maxBlocks, bag, actor, tracing, new BlockOptimizedHistory());
    }

    @SuppressWarnings("deprecation")
    EditSession(EventBus bus, World world, int maxBlocks, BlockBag bag, Actor actor, boolean tracing,
                ChangeSet changes) {
        this.changes = Objects.requireNonNull(changes);
        Objects.requireNonNull(bus);
        if (maxBlocks < -1) throw new IllegalArgumentException("maxBlocks >= -1 required");
        trace = tracing ? new EditTrace(actor) : null;
        this.world = world;
        if (world == null) {
            batch = null;
            chunks = null;
            effects = null;
            survival = new SurvivalModeExtent(new NullExtent(), NullWorld.getInstance());
            inventory = new BlockBagExtent(track(survival), bag);
            history = null;
            reorderMode = ReorderMode.MULTI_STAGE;
            reorder = new MultiStageReorder(track(inventory));
            filter = new MaskingExtent(track(reorder), Masks.alwaysTrue());
            limiter = new BlockChangeLimiter(track(filter), maxBlocks);
            beforeChange = beforeReorder = beforeHistory = track(limiter);
            return;
        }

        var event = new EditSessionEvent(world, actor, maxBlocks, null);
        var watchdog = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS)
            .getWatchdog();
        effects = new SideEffectExtent(world);
        survival = new SurvivalModeExtent(watch(track(effects), watchdog), world);
        var loading = track(new ChunkLoadingExtent(track(survival), world));
        var cache = track(new LastAccessExtentCache(loading));
        inventory = new BlockBagExtent(cache, bag);
        var inner = wrap(bus, event, Stage.BEFORE_CHANGE, track(inventory));
        beforeChange = track(new DataValidatorExtent(inner, world));
        batch = new BatchingExtent(inner);
        reorder = new MultiStageReorder(track(batch), false);
        chunks = new ChunkBatchingExtent(track(reorder), false);
        var middle = wrap(bus, event, Stage.BEFORE_REORDER, track(chunks));
        var observed = watch(middle, watchdog);
        beforeReorder = track(new DataValidatorExtent(observed, world));
        history = new ChangeSetExtent(observed, changes);
        filter = new MaskingExtent(track(history), Masks.alwaysTrue());
        limiter = new BlockChangeLimiter(track(filter), maxBlocks);
        var outer = wrap(bus, event, Stage.BEFORE_HISTORY, track(limiter));
        beforeHistory = track(new DataValidatorExtent(outer, world));
        effects.setPostEditSimulationEnabled(true);
    }

    private Extent watch(Extent extent, Watchdog watchdog) {
        if (watchdog == null) return extent;
        var ticking = new WatchdogTickingExtent(extent, watchdog);
        watchdogs.add(ticking);
        return track(ticking);
    }

    private Extent track(Extent extent) {
        return trace == null ? extent : trace.wrap(extent);
    }

    private Extent wrap(EventBus bus, EditSessionEvent template, Stage stage, Extent extent) {
        var event = template.clone(stage);
        event.setExtent(extent);
        event.setTracing(trace != null);
        bus.post(event);
        if (trace != null) trace.layers.addAll(event.getTracingExtents());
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

    // The deprecated EditSession setter selects the *default effects* for
    // true. Its getter, and LocalSession's setter, use the opposite convention.
    @Deprecated public void setFastMode(boolean enabled) {
        if (effects != null) effects.setSideEffectSet(enabled ? SideEffectSet.defaults() : SideEffectSet.none());
    }

    @Deprecated public boolean hasFastMode() {
        return effects != null && !effects.getSideEffectSet().doesApplyAny();
    }

    /** Retained for callers of WorldEdit 7.4, where this method no longer changes the queue. */
    public void enableStandardMode() {}

    @Deprecated public ReorderMode getReorderMode() { return reorderMode; }

    @Deprecated public void setReorderMode(ReorderMode mode) {
        if (world == null && mode == ReorderMode.FAST) mode = ReorderMode.MULTI_STAGE;
        if (commitRequired()) flush();
        reorderMode = mode;
        boolean staged = switch (mode) {
            case MULTI_STAGE -> true;
            case NONE, FAST -> false;
        };
        if (effects != null) effects.setPostEditSimulationEnabled(mode == ReorderMode.FAST);
        reorder.setEnabled(staged);
    }

    @Deprecated public boolean isQueueEnabled() {
        return reorderMode == ReorderMode.MULTI_STAGE && reorder.isEnabled();
    }

    @Deprecated public void enableQueue() { setReorderMode(ReorderMode.MULTI_STAGE); }

    @Deprecated public void disableQueue() {
        if (isQueueEnabled()) flush();
        setReorderMode(ReorderMode.NONE);
    }

    public boolean isBatchingChunks() {
        return chunks != null && chunks.isEnabled();
    }

    public void setBatchingChunks(boolean enabled) {
        if (chunks == null) {
            if (enabled) throw new UnsupportedOperationException("Chunk batching not supported by this session.");
            return;
        }
        if (!enabled && isBatchingChunks()) flush();
        chunks.setEnabled(enabled);
        batch.setEnabled(!enabled);
    }

    public boolean isBufferingEnabled() {
        return isBatchingChunks() || (effects != null && effects.isPostEditSimulationEnabled());
    }

    private boolean commitRequired() {
        return reorder.commitRequired() || (chunks != null && chunks.commitRequired())
            || (effects != null && effects.commitRequired());
    }

    public void disableBuffering() {
        if (commitRequired()) flush();
        if (effects != null) effects.setPostEditSimulationEnabled(false);
        // A still-active reorder or chunk buffer can cause a second observable commit.
        setReorderMode(ReorderMode.NONE);
        if (chunks != null) {
            chunks.setEnabled(false);
            batch.setEnabled(true);
        }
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

    public int morph(BlockVector3 position, double brushSize, int minErodeFaces, int numErodeIterations,
            int minDilateFaces, int numDilateIterations) throws MaxChangedBlocksException {
        return MorphBlocks.apply(this, position, brushSize, minErodeFaces, numErodeIterations,
                minDilateFaces, numDilateIterations);
    }

    public int makePumpkinPatches(BlockVector3 position, int apothem) throws MaxChangedBlocksException {
        var region = new CuboidRegion(getWorld(), position.add(-apothem, -5, -apothem),
            position.add(apothem, 10, apothem));
        return forest(region, 0.02, new com.sk89q.worldedit.function.generator.GardenPatchGenerator(this));
    }

    @Deprecated
    public int makeForest(BlockVector3 center, int size, double density, TreeGenerator.TreeType type)
            throws MaxChangedBlocksException {
        return makeForest(CuboidRegion.fromCenter(center, size), density, type);
    }

    @Deprecated
    public int makeForest(Region region, double density, TreeGenerator.TreeType type)
            throws MaxChangedBlocksException {
        return forest(region, density, new com.sk89q.worldedit.function.generator.ForestGenerator(this, type));
    }

    public int makeForest(BlockVector3 center, int size, double density, TreeType type)
            throws MaxChangedBlocksException {
        return makeForest(CuboidRegion.fromCenter(center, size), density, type);
    }

    public int makeForest(Region region, double density, TreeType type) throws MaxChangedBlocksException {
        return forest(region, density, new com.sk89q.worldedit.function.generator.TreeGenerator(this, type));
    }

    private int forest(Region region, double density, RegionFunction generator) throws MaxChangedBlocksException {
        var ground = new GroundFunction(new ExistingBlockMask(this), generator);
        var visitor = new LayerVisitor(Regions.asFlatRegion(region), Regions.minimumBlockY(region),
            Regions.maximumBlockY(region), ground);
        visitor.setMask(new NoiseFilter2D(new RandomNoise(), density));
        Operations.completeLegacy(visitor);
        return ground.getAffected();
    }

    public List<Countable<BlockState>> getBlockDistribution(Region region, boolean separateStates) {
        return getBlockDistribution(region, Masks.alwaysTrue(), separateStates);
    }

    public List<Countable<BlockState>> getBlockDistribution(Region region, Mask filter, boolean separateStates) {
        var counter = new BlockDistributionCounter(this, filter, separateStates);
        Operations.completeBlindly(new RegionVisitor(region, counter));
        return counter.getDistribution();
    }

    public int countBlocks(Region region, Set<BaseBlock> filter) {
        return countBlocks(region, new BlockMask(this, filter));
    }

    public int countBlocks(Region region, Mask filter) {
        var counter = new Counter();
        Operations.completeBlindly(new RegionVisitor(region, new RegionMaskingFilter(filter, counter)));
        return counter.getCount();
    }

    public <B extends BlockStateHolder<B>> int replaceBlocks(Region region, Set<BaseBlock> filter, B block)
            throws MaxChangedBlocksException {
        return replaceBlocks(region, filter, (Pattern) block);
    }

    public int replaceBlocks(Region region, Set<BaseBlock> filter, Pattern pattern)
            throws MaxChangedBlocksException {
        Mask mask = filter == null ? new ExistingBlockMask(this) : new BlockMask(this, filter);
        return replaceBlocks(region, mask, pattern);
    }

    public int replaceBlocks(Region region, Mask mask, Pattern pattern) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(mask);
        var replace = new BlockReplace(this, Objects.requireNonNull(pattern));
        var visitor = new RegionVisitor(region, new RegionMaskingFilter(mask, replace));
        Operations.completeLegacy(visitor);
        return visitor.getAffected();
    }

    public int getHighestTerrainBlock(int x, int z, int minY, int maxY) {
        return getHighestTerrainBlock(x, z, minY, maxY, null);
    }

    public int getHighestTerrainBlock(int x, int z, int minY, int maxY, Mask filter) {
        // A user mask replaces the material lookup and can observe each visit.
        for (int y = maxY; y >= minY; y--) {
            var point = BlockVector3.at(x, y, z);
            if (filter == null ? getBlock(point).getBlockType().getMaterial().isSolid() : filter.test(point)) {
                return y;
            }
            if (y == minY) break;
        }
        return minY;
    }

    private CuboidRegion removal(BlockVector3 position, int apothem, int height, boolean below) {
        Objects.requireNonNull(position);
        if (apothem < 1) throw new IllegalArgumentException("apothem >= 1");
        if (height < 1) throw new IllegalArgumentException("height >= 1");
        int edge = apothem - 1;
        return new CuboidRegion(getWorld(), position.add(-edge, 0, -edge),
            position.add(edge, below ? 1 - height : height - 1, edge));
    }

    public int removeAbove(BlockVector3 position, int apothem, int height) throws MaxChangedBlocksException {
        return setBlocks(removal(position, apothem, height, false), BlockTypes.AIR.getDefaultState());
    }

    public int removeBelow(BlockVector3 position, int apothem, int height) throws MaxChangedBlocksException {
        return setBlocks(removal(position, apothem, height, true), BlockTypes.AIR.getDefaultState());
    }

    public int removeNear(BlockVector3 position, Mask filter, int apothem) throws MaxChangedBlocksException {
        Objects.requireNonNull(position);
        if (apothem < 1) throw new IllegalArgumentException("apothem >= 1");
        var delta = BlockVector3.ONE.multiply(apothem - 1);
        var bounds = new CuboidRegion(getWorld(), position.subtract(delta), position.add(delta));
        return replaceBlocks(bounds, filter, BlockTypes.AIR.getDefaultState());
    }

    public int moveCuboidRegion(Region region, BlockVector3 direction, int distance, boolean copyAir,
                                Pattern replacement) throws MaxChangedBlocksException {
        return moveRegion(region, direction, distance, copyAir, replacement);
    }

    private enum Shape { SPHERE, CYLINDER, CONE, PYRAMID }

    // The second dimension is the thickness for a cone. Only pure offsets
    // are batched. The pattern sees every position in order, including
    // repeated axes, and any failure stops subsequent writes immediately.
    private int generate(Shape shape, BlockVector3 origin, Pattern pattern, double x, double y, double z,
                         int height, boolean filled) throws MaxChangedBlocksException {
        int[] page = new int[3 + 512 * 3];
        int affected = 0;
        do {
            int words = ShapePages.page(page, shape.ordinal(), x, y, z, height, filled);
            if (words < 0 || words > page.length - 3 || words % 3 != 0) {
                throw new IllegalStateException("Invalid shape page");
            }
            for (int i = 3; i < words + 3; i += 3) {
                if (setBlock(origin.add(page[i], page[i + 1], page[i + 2]), pattern)) affected++;
            }
        } while (page[0] >= 0);
        return affected;
    }

    public int makeSphere(BlockVector3 position, Pattern pattern, double radius, boolean filled)
            throws MaxChangedBlocksException {
        return makeSphere(position, pattern, radius, radius, radius, filled);
    }

    public int makeSphere(BlockVector3 position, Pattern pattern, double x, double y, double z, boolean filled)
            throws MaxChangedBlocksException {
        return generate(Shape.SPHERE, position, pattern, x, y, z, 0, filled);
    }

    public int makeCylinder(BlockVector3 position, Pattern pattern, double radius, int height, boolean filled)
            throws MaxChangedBlocksException {
        return makeCylinder(position, pattern, radius, radius, height, filled);
    }

    public int makeCylinder(BlockVector3 position, Pattern pattern, double x, double z, int height, boolean filled)
            throws MaxChangedBlocksException {
        if (height == 0) return 0;
        if (height < 0) {
            height = -height;
            position = position.subtract(0, height, 0);
        }
        // A floor-clamped start skips the ceiling query in the stock API.
        if (position.y() < world.getMinY()) {
            position = position.withY(world.getMinY());
        } else if (position.y() + height - 1 > world.getMaxY()) {
            height = world.getMaxY() - position.y() + 1;
        }
        return generate(Shape.CYLINDER, position, pattern, x, 0, z, height, filled);
    }

    public int makeCone(BlockVector3 position, Pattern pattern, double x, double z, int height,
                        boolean filled, double thickness) throws MaxChangedBlocksException {
        return generate(Shape.CONE, position, pattern, x, thickness, z, height, filled);
    }

    public int drawLine(Pattern pattern, BlockVector3 from, BlockVector3 to, double radius, boolean filled)
            throws MaxChangedBlocksException {
        return drawLine(pattern, List.of(from, to), radius, filled);
    }

    public int drawLine(Pattern pattern, List<BlockVector3> points, double radius, boolean filled)
            throws MaxChangedBlocksException {
        return drawPath(pattern, points, null, radius, filled);
    }

    public int drawSpline(Pattern pattern, List<BlockVector3> points, double tension, double bias,
                          double continuity, double quality, double radius, boolean filled)
            throws MaxChangedBlocksException {
        if (points.isEmpty()) throw new ArrayIndexOutOfBoundsException(0);
        return drawPath(pattern, points, new double[] { tension, bias, continuity, quality }, radius, filled);
    }

    private int drawPath(Pattern pattern, List<BlockVector3> points, double[] settings,
                         double radius, boolean filled) throws MaxChangedBlocksException {
        int count = points.size();
        if (count > 65_536) throw new IllegalArgumentException("Too many path vertices");
        int[] input = new int[count * 3];
        int i = 0;
        for (var p : points) {
            input[i++] = p.x();
            input[i++] = p.y();
            input[i++] = p.z();
        }
        if (i != input.length) throw new java.util.ConcurrentModificationException();
        int[] path = (int[]) EditPaths.draw(input, settings, radius, filled);
        if (path == null) throw new IllegalArgumentException("Invalid path settings or too many blocks");
        int affected = 0;
        // Patterns, masks and limits observe the running JDK's set order.
        for (i = 0; i < path.length; i += 3) {
            if (setBlock(BlockVector3.at(path[i], path[i + 1], path[i + 2]), pattern)) affected++;
        }
        return affected;
    }

    @Deprecated
    public final int makeShape(Region region, Vector3 zero, Vector3 unit, Pattern pattern, String code, boolean hollow)
            throws ExpressionException, MaxChangedBlocksException {
        return makeShape(region, new ScaleAndTranslateTransform(zero, unit), pattern, code, hollow,
                WorldEdit.getInstance().getConfiguration().calculationTimeout);
    }

    @Deprecated
    public final int makeShape(Region region, Vector3 zero, Vector3 unit, Pattern pattern, String code,
            boolean hollow, int timeout) throws ExpressionException, MaxChangedBlocksException {
        return makeShape(region, new ScaleAndTranslateTransform(zero, unit), pattern, code, hollow, timeout);
    }

    @Deprecated
    public final int makeShape(Region region, Vector3 zero, Vector3 unit, Pattern pattern, Expression expression,
            boolean hollow, int timeout) throws ExpressionException, MaxChangedBlocksException {
        return makeShape(region, new ScaleAndTranslateTransform(zero, unit), pattern, expression, hollow, timeout);
    }

    public int makeShape(Region region, Transform transform, Pattern pattern, String code, boolean hollow, int timeout)
            throws ExpressionException, MaxChangedBlocksException {
        var expression = Expression.compile(code, "x", "y", "z", "type", "data");
        expression.optimize();
        return makeShape(region, transform, pattern, expression, hollow, timeout);
    }

    public int makeShape(Region region, Transform transform, Pattern pattern, Expression expression,
            boolean hollow, int timeout) throws ExpressionException, MaxChangedBlocksException {
        return ExpressionShapes.blocks(this, region, transform, pattern, expression, hollow, timeout);
    }

    @Deprecated
    public final int makeBiomeShape(Region region, Vector3 zero, Vector3 unit, BiomeType biome, String code,
            boolean hollow) throws ExpressionException {
        return makeBiomeShape(region, new ScaleAndTranslateTransform(zero, unit), biome, code, hollow,
                WorldEdit.getInstance().getConfiguration().calculationTimeout);
    }

    @Deprecated
    public final int makeBiomeShape(Region region, Vector3 zero, Vector3 unit, BiomeType biome, String code,
            boolean hollow, int timeout) throws ExpressionException {
        return makeBiomeShape(region, new ScaleAndTranslateTransform(zero, unit), biome, code, hollow, timeout);
    }

    public int makeBiomeShape(Region region, Transform transform, BiomeType biome, String code,
            boolean hollow, int timeout) throws ExpressionException {
        return ExpressionShapes.biomes(this, region, transform, biome, ExpressionShapes.xyz(code), hollow, timeout);
    }

    @Deprecated
    public int deformRegion(Region region, Vector3 zero, Vector3 unit, String code)
            throws ExpressionException, MaxChangedBlocksException {
        return deformRegion(region, zero, unit, code, WorldEdit.getInstance().getConfiguration().calculationTimeout);
    }

    @Deprecated
    public int deformRegion(Region region, Vector3 zero, Vector3 unit, String code, int timeout)
            throws ExpressionException, MaxChangedBlocksException {
        return deformRegion(region, zero, unit, ExpressionShapes.xyz(code), timeout);
    }

    @Deprecated
    public int deformRegion(Region region, Vector3 zero, Vector3 unit, Expression expression, int timeout)
            throws ExpressionException, MaxChangedBlocksException {
        var transform = new ScaleAndTranslateTransform(zero, unit);
        return deformRegion(region, transform, expression, timeout, world, transform);
    }

    public int deformRegion(Region region, Transform target, String code, int timeout, InputExtent source,
            Transform transform) throws ExpressionException, MaxChangedBlocksException {
        return deformRegion(region, target, ExpressionShapes.xyz(code), timeout, source, transform);
    }

    public int deformRegion(Region region, Transform target, Expression expression, int timeout, InputExtent source,
            Transform transform) throws ExpressionException, MaxChangedBlocksException {
        return ExpressionShapes.deform(this, region, target, expression, timeout, source, transform);
    }

    public int makePyramid(BlockVector3 position, Pattern pattern, int size, boolean filled)
            throws MaxChangedBlocksException {
        return generate(Shape.PYRAMID, position, pattern, 0, 0, 0, size, filled);
    }

    public int center(Region region, Pattern pattern) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(pattern);
        var center = region.getCenter();
        int[] corners = new int[6];
        if (!EditGeometry.center(center.x(), center.y(), center.z(), corners)) {
            throw new IllegalStateException("Invalid center bounds");
        }
        return setBlocks(new CuboidRegion(getWorld(),
            BlockVector3.at(corners[0], corners[1], corners[2]),
            BlockVector3.at(corners[3], corners[4], corners[5])), pattern);
    }

    public int hollowOutRegion(Region region, int thickness, Pattern pattern) throws MaxChangedBlocksException {
        return HollowRegion.apply(this, region, thickness, pattern);
    }

    public int makeFaces(Region region, Pattern pattern) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(pattern);
        if (region instanceof CuboidRegion) return makeCuboidFaces(region, pattern);
        return new RegionShape(region).generate(this, pattern, true);
    }

    public int makeWalls(Region region, Pattern pattern) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(pattern);
        if (region instanceof CuboidRegion) return makeCuboidWalls(region, pattern);
        int floor = region.getMinimumPoint().y();
        int ceiling = region.getMaximumPoint().y();
        var sides = new RegionShape(region) {
            @Override protected BaseBlock getMaterial(int x, int y, int z, BaseBlock defaultMaterial) {
                // The wall callback accepts vertical probes past either cap
                // without calling a foreign region's contains method.
                return y < floor || y > ceiling ? defaultMaterial : super.getMaterial(x, y, z, defaultMaterial);
            }
        };
        return sides.generate(this, pattern, true);
    }

    private static Mask nearby(BlockVector3 origin, double radius) {
        return new RegionMask(new EllipsoidRegion(null, origin, Vector3.at(radius, radius, radius)));
    }

    public <B extends BlockStateHolder<B>> int fillXZ(BlockVector3 origin, B block, double radius, int depth,
            boolean recursive) throws MaxChangedBlocksException {
        return fillXZ(origin, (Pattern) block, radius, depth, recursive);
    }

    public int fillXZ(BlockVector3 origin, Pattern pattern, double radius, int depth, boolean recursive)
            throws MaxChangedBlocksException {
        Objects.requireNonNull(origin);
        Objects.requireNonNull(pattern);
        if (!(radius >= 0)) throw new IllegalArgumentException("radius >= 0");
        if (depth < 1) throw new IllegalArgumentException("depth >= 1");

        var area = new MaskIntersection(nearby(origin, radius),
                new BoundedHeightMask(FloodTraversal.floor(origin.y(), depth, getWorld().getMinY()),
                        Math.min(getWorld().getMaxY(), origin.y())),
                Masks.negate(new ExistingBlockMask(this)));
        var action = new BlockReplace(this, pattern);
        var operation = recursive ? new RecursiveVisitor(area, action)
                : new DownwardVisitor(area, action, origin.y());
        // An explicitly seeded fill replaces the origin even when already solid.
        operation.visit(origin);
        Operations.completeLegacy(operation);
        return operation.getAffected();
    }

    private static int flood(BlockVector3 origin, Mask seeds, RecursiveVisitor operation)
            throws MaxChangedBlocksException {
        for (var cell : CuboidRegion.fromCenter(origin, 1)) {
            if (seeds.test(cell)) operation.visit(cell);
        }
        Operations.completeLegacy(operation);
        return operation.getAffected();
    }

    public int drainArea(BlockVector3 origin, double radius) throws MaxChangedBlocksException {
        return drainArea(origin, radius, false);
    }

    public int drainArea(BlockVector3 origin, double radius, boolean waterlogged)
            throws MaxChangedBlocksException {
        Objects.requireNonNull(origin);
        if (!(radius >= 0)) throw new IllegalArgumentException("radius >= 0 required");

        var wet = waterlogged ? new BlockStateMask(this, Map.of("waterlogged", "true"), true) : null;
        var height = new BoundedHeightMask(getWorld().getMinY(), getWorld().getMaxY());
        var region = nearby(origin, radius);
        var liquid = getWorld().createLiquidMask();
        var area = new MaskIntersection(height, region, waterlogged ? new MaskUnion(liquid, wet) : liquid);
        var replace = new BlockReplace(this,
                waterlogged ? new WaterloggedRemover(this) : BlockTypes.AIR.getDefaultState());
        return flood(origin, area, new RecursiveVisitor(area, replace));
    }

    public int fixLiquid(BlockVector3 origin, double radius, BlockType fluid)
            throws MaxChangedBlocksException {
        Objects.requireNonNull(origin);
        if (!(radius >= 0)) throw new IllegalArgumentException("radius >= 0 required");

        var seeds = new BlockTypeMask(this, fluid);
        var target = new MaskUnion(seeds, Masks.negate(new ExistingBlockMask(this)));
        var spread = new MaskIntersection(new BoundedHeightMask(getWorld().getMinY(),
                Math.min(origin.y(), getWorld().getMaxY())), nearby(origin, radius), target);
        return flood(origin, seeds, new NonRisingVisitor(spread, new BlockReplace(this, fluid.getDefaultState())));
    }

    @Deprecated
    public <B extends BlockStateHolder<B>> int overlayCuboidBlocks(Region region, B block)
            throws MaxChangedBlocksException {
        return overlayCuboidBlocks(region, (Pattern) Objects.requireNonNull(block));
    }

    public int overlayCuboidBlocks(Region region, Pattern pattern) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        var offset = new RegionOffset(BlockVector3.UNIT_Y, new BlockReplace(this, pattern));
        var ground = new GroundFunction(new ExistingBlockMask(this), offset);
        Operations.completeLegacy(new LayerVisitor(Regions.asFlatRegion(region),
                Regions.minimumBlockY(region), Regions.maximumBlockY(region), ground));
        return ground.getAffected();
    }

    @Deprecated
    public final int thaw(BlockVector3 position, double radius) throws MaxChangedBlocksException {
        return thaw(position, radius, WorldEdit.getInstance().getConfiguration().defaultVerticalHeight);
    }

    public int thaw(BlockVector3 position, double radius, int height) throws MaxChangedBlocksException {
        return weather(position, radius, height, false, false);
    }

    @Deprecated
    public final int green(BlockVector3 position, double radius, boolean onlyNormalDirt)
            throws MaxChangedBlocksException {
        return green(position, radius, WorldEdit.getInstance().getConfiguration().defaultVerticalHeight,
                onlyNormalDirt);
    }

    public int green(BlockVector3 position, double radius, int height, boolean onlyNormalDirt)
            throws MaxChangedBlocksException {
        return weather(position, radius, height, true, onlyNormalDirt);
    }

    private int weather(BlockVector3 position, double radius, int height, boolean grass, boolean normal)
            throws MaxChangedBlocksException {
        Objects.requireNonNull(position);
        var primary = grass ? BlockTypes.GRASS_BLOCK.getDefaultState() : BlockTypes.AIR.getDefaultState();
        var water = grass ? null : BlockTypes.WATER.getDefaultState();

        // Both pairs of live height reads are observable on a custom world.
        // Rust emits the next X/Z page and exclusive lower bound. Read only
        // the current material, since a write callback can change later cells.
        int[] page = new int[7 + 2 * 512];
        page[0] = getWorld().getMinY();
        page[1] = getWorld().getMaxY();
        page[2] = getWorld().getMinY();
        page[3] = getWorld().getMaxY();
        int changed = 0;
        do {
            int count = WeatherColumns.page(page, position.x(), position.y(), position.z(), radius, height);
            if (count < 0) throw new IllegalArgumentException("Weather footprint exceeds integer bounds");
            for (int i = 0; i < count; i++) {
                for (int y = page[6]; y > page[5]; y--) {
                    var cell = BlockVector3.at(page[7 + i * 2], y, page[8 + i * 2]);
                    var type = getBlock(cell).getBlockType();
                    BlockState target;
                    if (grass) {
                        if (type == BlockTypes.DIRT || (!normal && type == BlockTypes.COARSE_DIRT)) {
                            target = primary;
                        } else if (type == BlockTypes.WATER || type == BlockTypes.LAVA
                                || type.getMaterial().isSolid()) {
                            break;
                        } else {
                            continue;
                        }
                    } else if (type == BlockTypes.ICE) {
                        target = water;
                    } else if (type == BlockTypes.SNOW) {
                        target = primary;
                    } else if (type.getMaterial().isAir()) {
                        continue;
                    } else {
                        break;
                    }
                    if (setBlock(cell, target)) changed++;
                    break;
                }
            }
        } while (page[4] >= 0);
        return changed;
    }

    @Deprecated
    public final int simulateSnow(BlockVector3 position, double radius) throws MaxChangedBlocksException {
        return simulateSnow(position, radius, WorldEdit.getInstance().getConfiguration().defaultVerticalHeight);
    }

    public int simulateSnow(BlockVector3 position, double radius, int height) throws MaxChangedBlocksException {
        // The public overload treats height as the upper Y. The snow command
        // constructs its own cylinder around the player's placement point.
        return simulateSnow(new CylinderRegion(position, Vector2.at(radius, radius), position.y(), height), false);
    }

    public int simulateSnow(FlatRegion region, boolean stack) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        var snow = new SnowSimulator(this, stack);
        Operations.completeLegacy(new LayerVisitor(region, region.getMinimumY(), region.getMaximumY(), snow));
        return snow.getAffected();
    }

    public int naturalizeCuboidBlocks(Region region) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        var naturalizer = new Naturalizer(this);
        Operations.completeLegacy(new LayerVisitor(Regions.asFlatRegion(region),
                Regions.minimumBlockY(region), Regions.maximumBlockY(region), naturalizer));
        return naturalizer.getAffected();
    }

    @Deprecated
    public final <B extends BlockStateHolder<B>> int makeCuboidFaces(Region region, B block)
            throws MaxChangedBlocksException {
        return makeCuboidFaces(region, (Pattern) block);
    }

    public int makeCuboidFaces(Region region, Pattern pattern) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(pattern);
        return setBlocks(CuboidRegion.makeCuboid(region).getFaces(), pattern);
    }

    public <B extends BlockStateHolder<B>> int makeCuboidWalls(Region region, B block)
            throws MaxChangedBlocksException {
        return makeCuboidWalls(region, (Pattern) block);
    }

    public int makeCuboidWalls(Region region, Pattern pattern) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(pattern);
        return setBlocks(CuboidRegion.makeCuboid(region).getWalls(), pattern);
    }

    public int stackCuboidRegion(Region region, BlockVector3 direction, int count, boolean copyAir)
            throws MaxChangedBlocksException {
        return stackCuboidRegion(region, direction, count, true, false, copyAir ? null : new ExistingBlockMask(this));
    }

    private static BlockVector3 sizeOf(Region region) {
        return region.getMaximumPoint().subtract(region.getMinimumPoint()).add(1, 1, 1);
    }

    public int stackCuboidRegion(Region region, BlockVector3 offset, int count,
            boolean entities, boolean biomes, Mask mask) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(offset);
        try {
            return stackRegionBlockUnits(region, offset.multiply(sizeOf(region)), count, entities, biomes, mask);
        } catch (RegionOperationException overlap) {
            throw new AssertionError(overlap);
        }
    }

    public int stackRegionBlockUnits(Region region, BlockVector3 offset, int count,
            boolean entities, boolean biomes, Mask mask) throws MaxChangedBlocksException, RegionOperationException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(offset);
        if (count < 1) throw new IllegalArgumentException("count >= 1 required");
        var size = sizeOf(region);
        if (EditGeometry.intersects(offset.x(), offset.y(), offset.z(), size.x(), size.y(), size.z())) {
            throw new RegionOperationException(TranslatableComponent.of("worldedit.stack.intersecting-region"));
        }
        var copy = new ForwardExtentCopy(this, region, this, region.getMinimumPoint());
        copy.setRepetitions(count);
        copy.setTransform(new AffineTransform().translate(offset));
        copy.setCopyingEntities(entities);
        copy.setCopyingBiomes(biomes);
        if (mask != null) copy.setSourceMask(mask);
        Operations.completeLegacy(copy);
        return copy.getAffected();
    }

    public int moveRegion(Region region, BlockVector3 offset, int multiplier, boolean copyAir, Pattern replacement)
            throws MaxChangedBlocksException {
        // This overload uses the opposite air-mask convention to stackCuboidRegion.
        Mask mask = copyAir ? new ExistingBlockMask(this) : null;
        return moveRegion(region, offset, multiplier, true, false, mask, replacement);
    }

    public int moveRegion(Region region, BlockVector3 offset, int multiplier,
            boolean entities, boolean biomes, Mask mask, Pattern replacement) throws MaxChangedBlocksException {
        Objects.requireNonNull(region);
        Objects.requireNonNull(offset);
        if (multiplier < 1) throw new IllegalArgumentException("multiplier >= 1 required");
        if (biomes && !(region instanceof FlatRegion)) {
            throw new IllegalArgumentException("can't copy biomes from non-flat region");
        }
        var origin = region.getMinimumPoint();
        var remove = new BlockReplace(this, replacement != null ? replacement : BlockTypes.AIR.getDefaultState());
        var overlap = new ForgetfulExtentBuffer(this, new RegionMask(region));
        var copy = new ForwardExtentCopy(this, region, overlap, origin);
        copy.setTransform(new AffineTransform().translate(offset.multiply(multiplier)));
        copy.setSourceFunction(remove);
        copy.setCopyingEntities(entities);
        copy.setRemovingEntities(entities);
        copy.setCopyingBiomes(biomes);
        if (mask != null) copy.setSourceMask(mask);

        // The live region only becomes populated during copy. Write overlap after all source removals.
        var writes = new RegionVisitor(overlap.asRegion(), new BlockReplace(this, overlap));
        var operation = new OperationQueue(copy, writes);
        if (biomes) operation.offer(new RegionVisitor(overlap.asRegion(), new BiomeReplace(this, overlap)));
        Operations.completeLegacy(operation);
        return copy.getAffected();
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
    @Override public void close() {
        flush();
        if (trace != null) trace.report();
    }
}
