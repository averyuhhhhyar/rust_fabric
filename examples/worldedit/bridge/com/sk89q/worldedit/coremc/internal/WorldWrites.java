// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.coremc.CoreMcAdapter;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import dev.rustfabric.worldedit.ApplyEffects;
import dev.rustfabric.worldedit.NativeNbt;
import net.minecraft.core.BlockPos;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.storage.TagValueInput;

/** Scope all write parameters to one call. Neighbor callbacks may perform nested edits. */
final class WorldWrites {
    private final CoreMcAdapter adapter;
    private final ServerLevel level;
    private final SideEffectSet effects;
    private final LevelChunk chunk;
    private final BlockPos at;

    WorldWrites(ServerLevel level, CoreMcAdapter adapter, BlockVector3 pos, SideEffectSet effects) {
        this.level = level;
        this.adapter = adapter;
        this.effects = effects;
        chunk = level.getChunk(pos.x() >> 4, pos.z() >> 4);
        at = adapter.toBlockPos(pos);
    }

    private BlockState validate(BlockState state) {
        return effects.shouldApply(SideEffect.VALIDATION)
            ? Block.updateFromNeighbourShapes(state, level, at) : state;
    }

    private boolean write(BlockState state) {
        int flags = effects.shouldApply(SideEffect.UPDATE) ? 0
            : Block.UPDATE_SKIP_ON_PLACE | Block.UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE;
        return chunk.setBlockState(at, state, flags) != null;
    }

    boolean set(BlockStateHolder<?> block) {
        var before = chunk.getBlockState(at);
        var target = validate(adapter.toNativeBlockState(block.toImmutableState()));
        boolean changed = write(target);
        if ((changed || before == target) && block instanceof BaseBlock base) {
            var data = base.getNbt();
            if (data != null) {
                var tag = NativeNbt.toMinecraft(data);
                tag.putInt("x", at.getX());
                tag.putInt("y", at.getY());
                tag.putInt("z", at.getZ());
                var id = base.getNbtId();
                if (!id.isBlank()) tag.putString("id", id);
                var tile = level.getChunkAt(at).getBlockEntity(at);
                if (tile == null) return false;
                changed = CoreMcLoggingProblemReporter.with(() -> "loading tile entity at " + at, reporter -> {
                    tile.loadWithComponents(TagValueInput.create(reporter, level.registryAccess(), tag));
                    tile.setChanged();
                    return true;
                });
            }
        }
        if (changed) notifyChanges(before, target);
        return changed;
    }

    void apply(com.sk89q.worldedit.world.block.BlockState previous) {
        var before = adapter.toNativeBlockState(previous);
        var current = chunk.getBlockState(at);
        var target = validate(current);
        if (target != current) write(target);
        if (effects.shouldApply(SideEffect.UPDATE)) target.onPlace(level, at, before, false);
        notifyChanges(before, target);
    }

    private void notifyChanges(BlockState before, BlockState target) {
        int mask = 0;
        for (var effect : effects.getSideEffectsToApply()) {
            // Delayed lighting is the only deferred notification in WorldNativeAccess.
            if (effect != SideEffect.LIGHTING || effects.getState(effect) == SideEffect.State.ON) {
                mask |= 1 << effect.ordinal();
            }
        }
        ApplyEffects.notifyAt(level, chunk, at, before, target, mask);
    }
}
