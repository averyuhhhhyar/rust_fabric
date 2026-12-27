package dev.rustfabric.tests;

import java.time.Instant;
import java.util.List;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents;
import net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.client.networking.v1.ServerboundPlayChannelEvents;
import net.fabricmc.fabric.api.entity.event.v1.EntityElytraEvents;
import net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents;
import net.fabricmc.fabric.api.event.client.player.ClientHotbarScrollEvents;
import net.fabricmc.fabric.api.event.player.PlayerBlockBreakEvents;
import net.fabricmc.fabric.api.event.client.player.ClientPreAttackCallback;
import net.fabricmc.fabric.api.event.player.AttackBlockCallback;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
import net.fabricmc.fabric.api.event.player.BlockEvents;
import net.fabricmc.fabric.api.event.player.ItemEvents;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.fabricmc.fabric.api.event.player.UseEntityCallback;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.network.chat.ChatType;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.EntityHitResult;

public final class FabricEventsTest implements FabricClientGameTest {
    private static void expect(InteractionResult actual, InteractionResult expected) {
        if (actual != expected) throw new AssertionError("Expected " + expected + ", got " + actual);
    }

    @Override
    public void runTest(ClientGameTestContext context) {
        try (var world = context.worldBuilder().create()) {
            world.getConnection().waitForChunksRender();
            context.waitTicks(5);
            new SectionChecks().run(context);
            context.runOnClient(client -> {
                var chat = ClientSendMessageEvents.ALLOW_CHAT.invoker();
                if (chat.allowSendChatMessage("deny ✓🦀") || !chat.allowSendChatMessage("allow ✓🦀")) {
                    throw new AssertionError("Wrong STOP_ON_FALSE decision");
                }
                var messages = ClientReceiveMessageEvents.ALLOW_GAME.invoker();
                if (messages.allowReceiveGameMessage(Component.literal("vote"), true)) {
                    throw new AssertionError("Wrong ALL_TRUE decision");
                }
                var player = client.player;
                var level = client.level;
                if (player == null || level == null) throw new AssertionError("No player or level");
                ClientHotbarScrollEvents.AFTER.invoker().afterScroll(player.getInventory(), 3, 5, -0.5, 1.25);

                var received = ClientReceiveMessageEvents.ALLOW_CHAT.invoker();
                var bound = ChatType.bind(ChatType.CHAT, player);
                if (received.allowReceiveChatMessage(Component.literal("anonymous projection"),
                        null, null, bound, Instant.EPOCH)
                        || !received.allowReceiveChatMessage(Component.literal("sender projection"),
                        null, player.getGameProfile(), bound, Instant.EPOCH)) {
                    throw new AssertionError("Wrong anonymous or unsigned chat decision");
                }
                ServerboundPlayChannelEvents.REGISTER.invoker().onChannelRegister(
                        player.connection, ClientPlayNetworking.getSender(), client,
                        List.of(Identifier.fromNamespaceAndPath("test", "projection")));

                var custom = EntityElytraEvents.CUSTOM.invoker();
                if (EntityElytraEvents.ALLOW.invoker().allowElytraFlight(player)
                        || !custom.useCustomElytra(player, true) || custom.useCustomElytra(player, false)) {
                    throw new AssertionError("Incorrect flight callback decision");
                }
                var sleep = EntitySleepEvents.SET_BED_OCCUPATION_STATE.invoker();
                var bed = new BlockPos(0, 64, 0);
                var air = Blocks.AIR.defaultBlockState();
                if (sleep.setBedOccupationState(player, bed, air, false)
                        || !sleep.setBedOccupationState(player, bed, air, true)) {
                    throw new AssertionError("Incorrect bed callback decision");
                }
                // Exercise five object arguments, including a null block entity.
                // Invoke the events directly so the test leaves the world unchanged.
                var pos = player.blockPosition();
                var state = level.getBlockState(pos);
                if (!PlayerBlockBreakEvents.BEFORE.invoker().beforeBlockBreak(level, player, pos, state, null)) {
                    throw new AssertionError("Unexpected block break cancellation");
                }
                PlayerBlockBreakEvents.AFTER.invoker().afterBlockBreak(level, player, pos, state, null);

                var pre = ClientPreAttackCallback.EVENT.invoker();
                if (!pre.onClientPlayerPreAttack(client, player, 41) ||
                        pre.onClientPlayerPreAttack(client, player, 0)) {
                    throw new AssertionError("Wrong STOP_ON_TRUE decision");
                }
                var hand = InteractionHand.MAIN_HAND;
                var hit = new BlockHitResult(player.position(), Direction.UP, pos, false);
                expect(AttackBlockCallback.EVENT.invoker().interact(player, level, hand, pos, Direction.UP),
                    InteractionResult.FAIL);
                expect(AttackEntityCallback.EVENT.invoker().interact(player, level, hand, player, null),
                    InteractionResult.SUCCESS_SERVER);
                expect(UseEntityCallback.EVENT.invoker().interact(player, level, hand, player, new EntityHitResult(player)),
                    InteractionResult.SUCCESS);
                expect(UseBlockCallback.EVENT.invoker().interact(player, level, hand, hit), InteractionResult.CONSUME);
                expect(UseItemCallback.EVENT.invoker().interact(player, level, InteractionHand.OFF_HAND),
                    InteractionResult.PASS);
                expect(ItemEvents.USE_ON.invoker().useOn(new UseOnContext(player, hand, hit)),
                    InteractionResult.TRY_WITH_EMPTY_HAND);
                expect(ItemEvents.USE.invoker().use(level, player, hand), null);
                expect(BlockEvents.USE_ITEM_ON.invoker().useItemOn(player.getItemInHand(hand), state, level, pos, player, hand, hit),
                    InteractionResult.SUCCESS);
                expect(BlockEvents.USE_WITHOUT_ITEM.invoker().useWithoutItem(state, level, pos, player, hit),
                    InteractionResult.PASS);
            });
        }
    }
}
