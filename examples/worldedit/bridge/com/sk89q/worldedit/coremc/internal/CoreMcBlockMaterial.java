// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.world.registry.BlockMaterial;
import net.minecraft.core.BlockPos;
import net.minecraft.world.Clearable;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.EntityBlock;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.PushReaction;

/** WorldEdit material lookups describe a type's default state in an empty view. */
public final class CoreMcBlockMaterial implements BlockMaterial {
    private final BlockState state;

    public CoreMcBlockMaterial(BlockState state) { this.state = state; }

    @Override public boolean isAir() { return state.isAir(); }
    @Override public boolean isPowerSource() { return state.isSignalSource(); }
    @Override public boolean isOpaque() { return state.canOcclude(); }
    @Override public boolean isTranslucent() { return !state.canOcclude(); }
    @Override public int getLightValue() { return state.getLightEmission(); }
    @Override public float getResistance() { return state.getBlock().getExplosionResistance(); }
    @Override public float getSlipperiness() { return state.getBlock().getFriction(); }
    @Override public boolean isTicksRandomly() { return state.isRandomlyTicking(); }
    @Override public boolean isBurnable() { return state.ignitedByLava(); }
    @Override public boolean isToolRequired() { return state.requiresCorrectToolForDrops(); }
    @Override public boolean isReplacedDuringPlacement() { return state.canBeReplaced(); }
    @Override public boolean isFragileWhenPushed() { return state.getPistonPushReaction() == PushReaction.POPPED; }
    @Override public boolean isUnpushable() { return state.getPistonPushReaction() == PushReaction.IMMOVEABLE; }

    @SuppressWarnings("deprecation")
    @Override public boolean isLiquid() { return state.liquid(); }

    @SuppressWarnings("deprecation")
    @Override public boolean isSolid() { return state.isSolid(); }

    @Deprecated
    @Override public boolean isMovementBlocker() { return isSolid(); }

    @Override
    public boolean isFullCube() {
        return Block.isShapeFullBlock(state.getShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO));
    }

    @Override
    public float getHardness() {
        return state.getDestroySpeed(EmptyBlockGetter.INSTANCE, BlockPos.ZERO);
    }

    @Override
    public boolean hasContainer() {
        return state.getBlock() instanceof EntityBlock owner
            && owner.newBlockEntity(BlockPos.ZERO, state) instanceof Clearable;
    }
}
