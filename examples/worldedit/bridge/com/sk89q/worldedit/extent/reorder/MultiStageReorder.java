// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.reorder;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.AbstractBufferingExtent;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.OperationQueue;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.function.operation.SetBlockMap;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockCategories;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.PlacementOrder;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/** JVM-owned callbacks and lazy NBT, with the same Rust stage planner as command edits. */
@Deprecated
public class MultiStageReorder extends AbstractBufferingExtent implements ReorderingExtent {
    public enum PlacementPriority { CLEAR_FINAL, CLEAR_LAST, CLEAR_LATE, FIRST, LATE, LAST, FINAL }

    private record Route(PlacementPriority place, PlacementPriority clear) {
        private static final Route DEFAULT = new Route(PlacementPriority.FIRST, null);
        private static final Map<String, Integer> TYPES = categories();
        private static final Map<String, Route> ROUTES = new ConcurrentHashMap<>();

        // Snapshot the platform's registered types once. Unregistered plugin
        // objects use FIRST and are never retained by the cache.
        private static Map<String, Integer> categories() {
            Map<String, Integer> types = new HashMap<>();
            for (var type : BlockType.REGISTRY) types.put(type.id(), 0);
            for (var group : List.of(BlockCategories.SAPLINGS, BlockCategories.FLOWER_POTS,
                    BlockCategories.BUTTONS, BlockCategories.ANVIL, BlockCategories.WOODEN_PRESSURE_PLATES,
                    BlockCategories.CARPETS, BlockCategories.WOOL_CARPETS, BlockCategories.RAILS,
                    BlockCategories.BEDS, BlockCategories.SMALL_FLOWERS)) {
                for (var type : group.getAll()) types.put(type.id(), 2);
            }
            for (var group : List.of(BlockCategories.DOORS, BlockCategories.BANNERS, BlockCategories.SIGNS)) {
                for (var type : group.getAll()) types.put(type.id(), 3);
            }
            return types;
        }

        private static Route of(BlockType type) {
            String id = type.id();
            Route cached = ROUTES.get(id);
            if (cached != null) return cached;
            Integer category = TYPES.get(id);
            if (category == null) return DEFAULT;
            return ROUTES.computeIfAbsent(id, key -> {
                int pair = PlacementOrder.slots(key.getBytes(StandardCharsets.UTF_8), category);
                if (pair == 0) throw new IllegalStateException("Invalid placement route");
                var order = PlacementPriority.values();
                int clear = pair >>> 8;
                return new Route(order[pair & 255], clear == 0 ? null : order[clear - 1]);
            });
        }
    }

    private final Map<PlacementPriority, BlockMap<BaseBlock>> stages = new HashMap<>();
    private boolean enabled;

    public MultiStageReorder(Extent extent) { this(extent, true); }

    public MultiStageReorder(Extent extent, boolean enabled) {
        super(extent);
        this.enabled = enabled;
    }

    public boolean isEnabled() { return enabled; }
    public void setEnabled(boolean enabled) { this.enabled = enabled; }
    public boolean commitRequired() { return enabled; }

    private void prepare() {
        if (stages.isEmpty()) {
            for (var stage : PlacementPriority.values()) stages.put(stage, BlockMap.createForBaseBlock());
        }
    }

    @Override public <B extends BlockStateHolder<B>> boolean setBlock(BlockVector3 point, B value)
            throws WorldEditException {
        if (!enabled) return setDelegateBlock(point, value);
        var old = getExtent().getBlock(point);
        var next = Route.of(value.getBlockType());
        var clear = Route.of(old.getBlockType()).clear();
        prepare();
        if (clear != null) {
            var air = value.getBlockType().getMaterial().isAir() ? value : BlockTypes.AIR.getDefaultState();
            stages.get(clear).put(point, air.toBaseBlock());
            if (value.getBlockType().getMaterial().isAir()) return !old.equalsFuzzy(value);
        }
        stages.get(next.place()).put(point, value.toBaseBlock());
        return !old.equalsFuzzy(value);
    }

    @Override protected BaseBlock getBufferedFullBlock(BlockVector3 point) {
        if (enabled) {
            // Buffered reads use the map's traversal order. Commit order is explicit below.
            for (var blocks : stages.values()) {
                var block = blocks.get(point);
                if (block != null) return block;
            }
        }
        return null;
    }

    @Override public Operation commitBefore() {
        if (!commitRequired()) return null;
        prepare();
        var operations = new OperationQueue();
        for (var priority : PlacementPriority.values()) {
            var blocks = stages.get(priority);
            operations.offer(new SetBlockMap(getExtent(), blocks) {
                @Override public Operation resume(RunContext run) throws WorldEditException {
                    var remaining = super.resume(run);
                    if (remaining == null) blocks.clear();
                    return remaining;
                }
            });
        }
        return operations;
    }
}
