package dev.rustfabric.tests;

import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.minecraft.client.gui.screens.inventory.InventoryScreen;
import net.minecraft.world.item.Items;

public final class InventoryTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext context) {
        try (var world = context.worldBuilder().create()) {
            world.getConnection().waitForChunksRender();
            world.getServer().runCommand("clear @a");
            world.getServer().runCommand("item replace entity @a hotbar.3 with minecraft:diamond 3");
            world.getServer().runCommand("item replace entity @a inventory.0 with minecraft:apple 1");
            context.waitFor(client -> {
                if (client.player == null) return false;
                var inventory = client.player.getInventory();
                var stack = inventory.getItem(3);
                return stack.is(Items.DIAMOND) && stack.getCount() == 3 && inventory.getItem(9).is(Items.APPLE);
            });
            context.waitForScreen(null);
            context.waitTicks(3);
            for (int i = 0; i < 2; i++) {
                context.runOnClient(client -> client.gui.setScreen(new InventoryScreen(client.player)));
                context.waitForScreen(InventoryScreen.class);
                context.waitTicks(6);
                context.setScreen(() -> null);
                context.waitForScreen(null);
                context.waitTicks(3);
            }
        }
        System.out.println("RUST_FABRIC_INVENTORY_TEST_COMPLETE");
    }
}
