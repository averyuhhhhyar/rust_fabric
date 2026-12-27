// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.core.BlockPos;
import net.minecraft.server.level.FullChunkStatus;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.redstone.ExperimentalRedstoneUtils;

/**
 * WorldNativeAccess.applySideEffects for existing blocks. Vanilla's ordinary
 * setBlock fast path can skip notifications when the state is unchanged.
 */
public final class ApplyEffects {
    private ApplyEffects() {}

    // Bit indices are the ordinals of util::side_effect_set::SideEffect.
    private static final int LIGHTING = 1;
    private static final int NEIGHBORS = 1 << 1;
    private static final int UPDATE = 1 << 2;
    private static final int VALIDATION = 1 << 3;
    private static final int ENTITY_AI = 1 << 4;
    private static final int EVENTS = 1 << 5;
    private static final int POI_UPDATE = 1 << 6;
    private static final int NETWORK = 1 << 7;

    public static void apply(ServerLevel world, int[] points, int effects) {
        if (!world.getServer().isSameThread()) {
            throw new IllegalStateException("Block updates require the server thread");
        }
        if (points.length % 3 != 0 || points.length > 3 * 65536 || (effects & ~255) != 0) {
            throw new IllegalArgumentException("Invalid update batch");
        }
        for (int i = 0; i < points.length; i += 3) {
            var pos = new BlockPos(points[i], points[i + 1], points[i + 2]);
            if (world.isInWorldBounds(pos)) {
                applyAt(world, pos, null, effects);
            }
        }
    }

    /** Complete FAST updates after all placements, preserving prior states for callbacks. */
    public static void commit(ServerLevel world, int[] rows, int count, int effects) {
        if (!world.getServer().isSameThread()) {
            throw new IllegalStateException("Block updates require the server thread");
        }
        if (count < 0 || count > rows.length / 4 || count > 4096 || (effects & ~255) != 0) {
            throw new IllegalArgumentException("Invalid post-edit batch");
        }
        for (int i = 0; i < count * 4; i += 4) {
            var pos = new BlockPos(rows[i], rows[i + 1], rows[i + 2]);
            if (!world.isInWorldBounds(pos)) continue;
            int encoded = rows[i + 3];
            int id = encoded < 0 ? ~encoded : encoded;
            BlockState previous = Block.stateById(id);
            if (Block.getId(previous) != id) throw new IllegalArgumentException("Invalid prior state");
            if (encoded < 0 && world.getBlockState(pos) != previous) continue;
            applyAt(world, pos, previous, effects);
        }
    }

    private static void applyAt(ServerLevel world, BlockPos pos, BlockState previous, int effects) {
        var chunk = world.getChunkAt(pos);
        var state = chunk.getBlockState(pos);
        // Bulk placement goes through Level.setBlock, which already
        // updates the POI. Only a subsequent validation write through
        // LevelChunk can change it here. Other effects need the pre-edit
        // state, including when several rows wrote this one position.
        var registered = state;
        var old = previous == null ? state : previous;
        if ((effects & VALIDATION) != 0) {
            // FAST stores the pre-edit state for callbacks, but validation
            // must inspect the state already placed in the live chunk.
            var valid = Block.updateFromNeighbourShapes(state, world, pos);
            if (valid != state) {
                state = valid;
                int flags = (effects & UPDATE) != 0 ? 0
                    : Block.UPDATE_SKIP_ON_PLACE | Block.UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE;
                chunk.setBlockState(pos, state, flags);
            }
        }
        if ((effects & UPDATE) != 0) {
            state.onPlace(world, pos, old, false);
        }
        notifyChanged(world, chunk, pos, old, state, registered, effects);
    }

    /** Scalar writes supply their actual previous state, even for a tile-only change. */
    public static void notifyAt(ServerLevel world, LevelChunk chunk, BlockPos pos,
            BlockState old, BlockState state, int effects) {
        if (!world.getServer().isSameThread()) {
            throw new IllegalStateException("Block updates require the server thread");
        }
        notifyChanged(world, chunk, pos, old, state, old, effects);
    }

    private static void notifyChanged(ServerLevel world, LevelChunk chunk, BlockPos pos,
            BlockState old, BlockState state, BlockState registered, int effects) {
        if ((effects & LIGHTING) != 0) {
            world.getChunkSource().getLightEngine().checkBlock(pos);
        }
        // On-place callbacks can change the block. Do not dispatch stale events.
        if (chunk.getBlockState(pos) != state) {
            return;
        }
        var status = chunk.getFullStatus();
        if (status != null && status.isOrAfter(FullChunkStatus.BLOCK_TICKING)) {
            if ((effects & ENTITY_AI) != 0) {
                world.sendBlockUpdated(pos, old, state, Block.UPDATE_NEIGHBORS | Block.UPDATE_CLIENTS);
            } else if ((effects & NETWORK) != 0) {
                world.getChunkSource().blockChanged(pos);
            }
        }
        if ((effects & NEIGHBORS) != 0) {
            if ((effects & EVENTS) != 0) {
                world.updateNeighborsAt(pos, old.getBlock());
            } else {
                world.updateNeighborsAt(pos, old.getBlock(),
                    ExperimentalRedstoneUtils.initialOrientation(world, null, null));
            }
            if (state.hasAnalogOutputSignal()) {
                world.updateNeighbourForOutputSignal(pos, state.getBlock());
            }
            old.affectNeighborsAfterRemoval(world, pos, false);
            old.updateIndirectNeighbourShapes(world, pos, Block.UPDATE_CLIENTS, 512);
            state.updateNeighbourShapes(world, pos, Block.UPDATE_CLIENTS, 512);
            state.updateIndirectNeighbourShapes(world, pos, Block.UPDATE_CLIENTS, 512);
        }
        if ((effects & POI_UPDATE) != 0 && registered != state) {
            world.updatePOIOnBlockStateChange(pos, registered, state);
        }
    }
}
