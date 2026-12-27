package dev.rustfabric.tests;

import dev.tests.rustfabric_1lifecycle.ContentMenus;
import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.gui.screens.inventory.ContainerScreen;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;

final class MenuClientChecks {
    private static InteractionResult use(Player player, InteractionHand hand) {
        return BuiltInRegistries.ITEM.getOptional(Identifier.parse("rustfabric_lifecycle:plain")).orElseThrow()
            .use(player.level(), player, hand);
    }

    static void run(ClientGameTestContext context, TestSingleplayerContext world) {
        var server = world.getServer();
        var initial = new AtomicInteger();
        server.runOnServer(game -> {
            var player = game.getPlayerList().getPlayers().getFirst();
            initial.set(player.getInventory().countItem(Items.APPLE));
            if (use(player, InteractionHand.MAIN_HAND) != InteractionResult.SUCCESS_SERVER
                    || !(player.containerMenu instanceof ContentMenus.Tray tray)) {
                throw new AssertionError("Server failed to open the menu via Rust");
            }
            tray.getContainer().setItem(0, new ItemStack(Items.APPLE, 7));
            tray.broadcastChanges();
        });
        context.waitFor(client -> client.gui.screen() instanceof ContainerScreen
            && client.player.containerMenu instanceof ContentMenus.Tray tray
            && tray.getSlot(0).getItem().getCount() == 7, 200);
        context.runOnClient(client -> {
            var tray = (ContentMenus.Tray) client.player.containerMenu;
            if (!client.gui.screen().getTitle().getString().equals("Rust tray")
                    || tray.getRowCount() != 2 || tray.payload() != Integer.MIN_VALUE
                    || use(client.player, InteractionHand.OFF_HAND) != InteractionResult.CONSUME) {
                throw new AssertionError("Wrong client screen, opening payload or synchronized slot");
            }
            client.player.closeContainer();
        });
        context.waitFor(client -> client.player.containerMenu == client.player.inventoryMenu
            && client.player.getInventory().countItem(Items.APPLE) == initial.get() + 7, 200);
        server.runOnServer(game -> {
            var player = game.getPlayerList().getPlayers().getFirst();
            if (player.containerMenu != player.inventoryMenu
                    || player.getInventory().countItem(Items.APPLE) != initial.get() + 7
                    || use(player, InteractionHand.OFF_HAND) != InteractionResult.PASS) {
                throw new AssertionError("Menu did not close and return each item once");
            }
        });
    }
}
