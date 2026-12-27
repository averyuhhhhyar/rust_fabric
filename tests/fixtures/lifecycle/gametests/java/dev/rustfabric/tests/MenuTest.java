package dev.rustfabric.tests;

import dev.tests.rustfabric_1lifecycle.ContentMenus;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.GameType;

public final class MenuTest {
    private static final Identifier TRAY = Identifier.parse("rustfabric_lifecycle:tray");

    @GameTest
    public void slotsAndClose(GameTestHelper test) {
        var player = (ServerPlayer) test.makeMockServerPlayer(GameType.SURVIVAL);
        var foreign = test.makeMockServerPlayer(GameType.SURVIVAL);
        var inventory = player.getInventory();
        inventory.clearContent();
        var type = ContentMenus.type(TRAY);
        test.assertTrue(type == BuiltInRegistries.MENU.getOptional(TRAY).orElseThrow(), "Registered menu type");
        var tray = type.create(1, inventory, Integer.MIN_VALUE);
        player.containerMenu = tray;
        int cells = tray.getContainer().getContainerSize();
        test.assertTrue(cells == 18 && tray.getRowCount() == 2 && tray.stillValid(player)
            && !tray.stillValid(foreign), "Menu grid and owner");
        inventory.setItem(9, new ItemStack(Items.APPLE, 7));
        test.assertTrue(tray.quickMoveStack(foreign, cells).isEmpty()
            && tray.quickMoveStack(player, -1).isEmpty()
            && tray.quickMoveStack(player, tray.slots.size()).isEmpty(), "Invalid transfers");
        test.assertTrue(tray.quickMoveStack(player, cells).getCount() == 7
            && inventory.countItem(Items.APPLE) == 0 && tray.getSlot(0).getItem().getCount() == 7,
            "Shift-click into menu");
        var probe = BuiltInRegistries.ITEM.getOptional(Identifier.parse("rustfabric_lifecycle:plain")).orElseThrow();
        test.assertTrue(probe.use(player.level(), player, InteractionHand.OFF_HAND) == InteractionResult.CONSUME,
            "Typed Rust view of current payload, cell and outside-grid index");
        test.assertTrue(tray.quickMoveStack(player, 0).getCount() == 7
            && tray.quickMoveStack(player, 0).isEmpty()
            && inventory.countItem(Items.APPLE) == 7 && tray.getContainer().isEmpty(),
            "Shift-click back exactly once");
        test.assertTrue(probe.use(player.level(), player, InteractionHand.OFF_HAND) == InteractionResult.SUCCESS,
            "Rust sees an empty cell after a transfer, never a stale snapshot");
        tray.removed(foreign);
        test.assertTrue(tray.stillValid(player), "Another player cannot close the tray");
        player.doCloseContainer();
        test.assertTrue(!tray.stillValid(player) && tray.quickMoveStack(player, 0).isEmpty()
            && probe.use(player.level(), player, InteractionHand.OFF_HAND) == InteractionResult.PASS,
            "Closed menu is stale");

        dropOnClose(test, false);
        dropOnClose(test, true);
        test.succeed();
    }

    private static void dropOnClose(GameTestHelper test, boolean disconnect) {
        var level = test.getLevel();
        var player = (ServerPlayer) test.makeMockServerPlayer(GameType.SURVIVAL);
        player.snapTo(test.absolutePos(new BlockPos(1, 1, 1)), 0, 0);
        var inventory = player.getInventory();
        inventory.clearContent();
        var tray = ContentMenus.type(TRAY).create(2, inventory, Integer.MAX_VALUE);
        player.containerMenu = tray;
        tray.getContainer().setItem(17, new ItemStack(Items.RABBIT_HIDE, 7));
        tray.setCarried(new ItemStack(Items.RABBIT_HIDE, 2));
        if (disconnect) {
            player.disconnect();
        } else {
            for (int i = 0; i < 36; i++) inventory.setItem(i, new ItemStack(Items.STONE, 64));
            test.assertTrue(tray.quickMoveStack(player, 17).isEmpty(), "Full inventory rejects transfer");
        }
        player.doCloseContainer();
        tray.removed(player);
        var drops = level.getEntitiesOfClass(ItemEntity.class, player.getBoundingBox().inflate(2),
            item -> item.getItem().is(Items.RABBIT_HIDE));
        test.assertTrue(tray.getCarried().isEmpty() && tray.getContainer().isEmpty()
            && inventory.countItem(Items.RABBIT_HIDE) == 0
            && drops.stream().mapToInt(item -> item.getItem().getCount()).sum() == 9,
            "Cursor and remaining items drop exactly once on " + (disconnect ? "disconnect" : "overflow"));
        drops.forEach(ItemEntity::discard);
    }
}
