package dev.rustfabric.tests;

import java.util.UUID;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;

/** Verify custom codecs over both the inventory connection and the saved world. */
record ComponentChecks(UUID owner, int slot) {
    static ComponentChecks store(ClientGameTestContext context, TestSingleplayerContext world) {
        var saved = world.getServer().computeOnServer(server -> {
            var player = server.getPlayerList().getPlayers().getFirst();
            var stack = BuiltInRegistries.ITEM.getOptional(Identifier.parse("rustfabric_lifecycle:counter"))
                .orElseThrow().getDefaultInstance();
            int slot = player.getInventory().getFreeSlot();
            if (slot < 0) throw new AssertionError("No free slot for component probe");
            var held = player.getMainHandItem();
            player.setItemInHand(InteractionHand.MAIN_HAND, stack);
            player.getInventory().setItem(slot, held);
            activate(player, InteractionResult.SUCCESS_SERVER);
            return new ComponentChecks(player.getUUID(), slot);
        });
        context.waitFor(client -> matches(client.player.getMainHandItem(), true), 200);
        context.runOnClient(client -> {
            activate(client.player, InteractionResult.SUCCESS);
            if (!matches(client.player.getMainHandItem(), true)) throw new AssertionError("Client mutated the stack");
        });
        world.getServer().runOnServer(server -> {
            var player = server.getPlayerList().getPlayers().getFirst();
            var stack = player.getMainHandItem();
            player.setItemInHand(InteractionHand.MAIN_HAND, player.getInventory().getItem(saved.slot));
            player.getInventory().setItem(saved.slot, stack);
        });
        context.waitFor(client -> saved.matches(client.player, true), 200);
        return saved;
    }

    void verify(ClientGameTestContext context, TestSingleplayerContext world) {
        context.waitFor(client -> matches(client.player, true), 200);
        world.getServer().runOnServer(server -> {
            var player = server.getPlayerList().getPlayers().getFirst();
            if (!matches(player, true)) throw new AssertionError("Component codec changed saved values");
            var stack = player.getInventory().removeItemNoUpdate(slot);
            var previous = player.getMainHandItem();
            try {
                player.setItemInHand(InteractionHand.MAIN_HAND, stack);
                activate(player, InteractionResult.SUCCESS_SERVER);
            } finally {
                player.setItemInHand(InteractionHand.MAIN_HAND, previous);
                player.getInventory().setItem(slot, stack);
            }
            if (!matches(player, false)) throw new AssertionError("Saved stack no longer handled by Rust");
        });
        context.waitFor(client -> matches(client.player, false), 200);
    }

    private static void activate(Player player, InteractionResult expected) {
        var result = player.getMainHandItem().getItem().use(player.level(), player, InteractionHand.MAIN_HAND);
        if (result != expected) throw new AssertionError("Component action rejected");
    }

    private boolean matches(Player player, boolean present) {
        return owner.equals(player.getUUID()) && matches(player.getInventory().getItem(slot), present);
    }

    private static boolean matches(ItemStack stack, boolean present) {
        var id = Identifier.parse("rustfabric_lifecycle:counter");
        if (!stack.is(BuiltInRegistries.ITEM.getOptional(id).orElseThrow())) return false;
        var registry = BuiltInRegistries.DATA_COMPONENT_TYPE;
        Object count = stack.get(registry.getOptional(id).orElseThrow());
        Object locked = stack.get(registry.getOptional(Identifier.parse("rustfabric_lifecycle:locked")).orElseThrow());
        return present ? Integer.valueOf(Integer.MIN_VALUE).equals(count) && Boolean.FALSE.equals(locked)
            : count == null && locked == null;
    }
}
