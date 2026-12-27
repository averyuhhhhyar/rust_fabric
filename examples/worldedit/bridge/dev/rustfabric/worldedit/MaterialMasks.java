// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.level.block.state.properties.BooleanProperty;
import net.minecraft.world.level.block.state.properties.EnumProperty;
import net.minecraft.world.level.block.state.properties.IntegerProperty;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;

/** CoreMcBlockRegistry resolves materials by type, independent of placed properties. */
public final class MaterialMasks {
    private MaterialMasks() {}

    @SuppressWarnings("deprecation")
    public static boolean solid(int id) {
        return Block.stateById(id).getBlock().defaultBlockState().isSolid();
    }

    public static boolean fullCube(int id) {
        var state = Block.stateById(id).getBlock().defaultBlockState();
        return Block.isShapeFullBlock(state.getShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO));
    }

    /** Distinguish typed conversions from ordinary string enum matching. */
    public static int propertyKind(int id, String name) {
        var type = Block.stateById(id).getBlock();
        var property = type.getStateDefinition().getProperty(name);
        if (property instanceof BooleanProperty) return 1;
        if (property instanceof IntegerProperty) return 2;
        if (property instanceof EnumProperty<?> && property.getValueClass() == Direction.class) return 3;
        return 0;
    }
}
