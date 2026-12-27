// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.FuzzyBlockState;
import net.minecraft.world.level.block.Block;

/** Map canonical states on demand. Invalid game IDs can otherwise alias air. */
final class CoreMcStateIds implements BlockStateIdAccess.Resolver {
    private final CoreMcTransmogrifier states;

    CoreMcStateIds(CoreMcTransmogrifier states) { this.states = states; }

    @Override
    public int id(BlockState state) {
        var type = state.getBlockType();
        if (state instanceof FuzzyBlockState || BlockType.REGISTRY.get(type.id()) != type) {
            return BlockStateIdAccess.invalidId();
        }
        var nativeState = states.transmogToMinecraft(state);
        int id = Block.getId(nativeState);
        return Block.stateById(id) == nativeState ? id : BlockStateIdAccess.invalidId();
    }

    @Override
    public BlockState state(int id) {
        var nativeState = Block.stateById(id);
        return Block.getId(nativeState) == id ? states.transmogToWorldEdit(nativeState) : null;
    }
}
