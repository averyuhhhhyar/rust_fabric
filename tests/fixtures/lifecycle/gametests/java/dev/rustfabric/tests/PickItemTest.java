package dev.rustfabric.tests;

import net.fabricmc.fabric.api.event.player.PlayerPickItemEvents;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.Blocks;

public final class PickItemTest {
    @GameTest
    public void borrowedStacks(GameTestHelper test) {
        var player = (ServerPlayer) test.makeMockServerPlayer(GameType.CREATIVE);
        var main = new ItemStack(Items.DIAMOND, 3);
        var off = new ItemStack(Items.APPLE, 2);
        player.setItemInHand(InteractionHand.MAIN_HAND, main);
        player.setItemInHand(InteractionHand.OFF_HAND, off);
        var block = PlayerPickItemEvents.BLOCK.invoker();
        var pos = new BlockPos(0, 64, 0);
        var state = Blocks.STONE.defaultBlockState();
        test.assertTrue(block.onPickItemFromBlock(player, pos, state, true) == main, "First stack");
        test.assertTrue(block.onPickItemFromBlock(player, pos, state, false) == off, "Later stack");
        test.assertTrue(block.onPickItemFromBlock(player, pos.above(), state, false) == null, "No block choice");
        var entity = PlayerPickItemEvents.ENTITY.invoker();
        test.assertTrue(entity.onPickItemFromEntity(player, player, true) == main, "Entity stack");
        test.assertTrue(entity.onPickItemFromEntity(player, player, false) == null, "No entity choice");
        player.setItemInHand(InteractionHand.MAIN_HAND, ItemStack.EMPTY);
        test.assertTrue(block.onPickItemFromBlock(player, pos, state, true) == ItemStack.EMPTY, "Empty stack stops");
        test.succeed();
    }
}
