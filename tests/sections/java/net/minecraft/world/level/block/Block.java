package net.minecraft.world.level.block;

import net.minecraft.world.level.block.state.BlockState;

public final class Block {
    public static int getId(BlockState state) {
        return state.id();
    }
}
