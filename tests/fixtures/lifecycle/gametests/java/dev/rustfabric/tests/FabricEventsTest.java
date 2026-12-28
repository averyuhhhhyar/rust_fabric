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
import net.fabricmc.fabric.api.util.EventResult;
import net.minecraft.core.BlockPos;
import net.minecraft.world.entity.player.Player;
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
import net.minecraft.world.phys.Vec3;

public final class FabricEventsTest implements FabricClientGameTest {
    private static void expect(InteractionResult actual, InteractionResult expected) {
        if (actual != expected) throw new AssertionError("Expected " + expected + ", got " + actual);
    }

    private static void messageModifiers(net.minecraft.client.multiplayer.ClientPacketListener connection) {
        var styled = Component.literal("rf-styled").withColor(0xfedcba);
        var root = Component.literal("rf-root").append(styled);
        var game = ClientReceiveMessageEvents.MODIFY_GAME.invoker();
        if (game.modifyReceivedGameMessage(root, true) != styled
                || game.modifyReceivedGameMessage(root, false) != root
                || ClientReceiveMessageEvents.MODIFY_TITLE.invoker().modifyReceivedTitle(root) != styled
                || ClientReceiveMessageEvents.MODIFY_SUBTITLE.invoker().modifyReceivedSubtitle(root) != styled
                || !root.getString().equals("rf-rootrf-styled")) {
            throw new AssertionError("Component chain lost styling or changed the input");
        }
        var chat = ClientSendMessageEvents.MODIFY_CHAT.invoker();
        String unchanged = new String(new char[]{'x', 0, 0xd800});
        if (chat.modifySendChatMessage(unchanged) != unchanged) {
            throw new AssertionError("Changed an unpaired surrogate");
        }
        String equal = "rf-equal";
        if (chat.modifySendChatMessage(equal) != equal) {
            throw new AssertionError("Equal result lost String identity");
        }
        String raw = chat.modifySendChatMessage(new String(new char[]{0xdc01}));
        if (!raw.equals(new String(new char[]{0xd800, 0}))) {
            throw new AssertionError("Lost UTF-16 code units");
        }
        if (!chat.modifySendChatMessage("rf-stage").equals("rf-end")
                || !chat.modifySendChatMessage("rf-stage").equals("rf-late")) {
            throw new AssertionError("Wrong text or late registration order");
        }
        var command = ClientSendMessageEvents.MODIFY_COMMAND.invoker();
        if (!command.modifySendCommandMessage("rf-change").equals("rf-final")) {
            throw new AssertionError("Wrong command chain");
        }
        // Exercise the actual mixin cancellation path before any packet is sent.
        connection.sendChat("deny ✓🦀");
        connection.sendCommand("rf-deny");
    }

    @Override
    public void runTest(ClientGameTestContext context) {
        net.fabricmc.fabric.api.client.gametest.v1.world.TestWorldSave save;
        ComponentChecks components;
        ItemClientChecks.SavedInventory inventory;
        java.util.UUID actor;
        FluidClientChecks.SavedLiquid liquid;
        SwitchChecks dial;
        try (var world = context.worldBuilder().create()) {
            save = world.getWorldSave();
            world.getConnection().waitForChunksRender();
            context.waitTicks(5);
            world.getServer().runOnServer(game ->
                PickItemTest.decorate(game, game.getPlayerList().getPlayers().getFirst()));
            RenderChecks.before(context);
            new SectionChecks().run(context);
            context.runOnClient(client -> {
                var chat = ClientSendMessageEvents.ALLOW_CHAT.invoker();
                if (chat.allowSendChatMessage("deny ✓🦀") || !chat.allowSendChatMessage("allow ✓🦀")) {
                    throw new AssertionError("Wrong STOP_ON_FALSE decision");
                }
                messageModifiers(java.util.Objects.requireNonNull(client.getConnection()));
                var messages = ClientReceiveMessageEvents.ALLOW_GAME.invoker();
                if (messages.allowReceiveGameMessage(Component.literal("vote"), true)) {
                    throw new AssertionError("Wrong ALL_TRUE decision");
                }
                var player = client.player;
                var level = client.level;
                if (player == null || level == null) throw new AssertionError("No player or level");
                MobRendererChecks.run(client);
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
                var allowBed = EntitySleepEvents.ALLOW_BED.invoker();
                var monsters = EntitySleepEvents.ALLOW_NEARBY_MONSTERS.invoker();
                if (allowBed.allowBed(player, bed, air, true) != EventResult.ALLOW
                        || allowBed.allowBed(player, bed, air, false) != EventResult.DENY
                        || monsters.allowNearbyMonsters(player, bed, true) != EventResult.ALLOW
                        || monsters.allowNearbyMonsters(player, bed, false) != EventResult.PASS) {
                    throw new AssertionError("Wrong three-way permission decision");
                }
                var attempts = EntitySleepEvents.ALLOW_SLEEPING.invoker();
                if (attempts.allowSleep(player, bed) != Player.BedSleepingProblem.NOT_SAFE
                        || attempts.allowSleep(player, bed.above()) != null) {
                    throw new AssertionError("Wrong first sleeping problem");
                }
                var wake = EntitySleepEvents.MODIFY_WAKE_UP_POSITION.invoker();
                var supplied = wake.modifyWakeUpPosition(player, bed, air, null);
                var previous = new Vec3(-0.0, Double.longBitsToDouble(0x7ff8000000001234L), 4);
                if (supplied == null || !supplied.equals(new Vec3(2.5, 66, 3.5))
                        || wake.modifyWakeUpPosition(player, bed, air, previous) != null
                        || wake.modifyWakeUpPosition(player, bed.above(), air, previous) != previous
                        || wake.modifyWakeUpPosition(player, bed.above(), air, null) != null) {
                    throw new AssertionError("Invalid nullable wake position chain");
                }
                var facing = EntitySleepEvents.MODIFY_SLEEPING_DIRECTION.invoker();
                if (facing.modifySleepDirection(player, bed, Direction.NORTH) != Direction.WEST
                        || facing.modifySleepDirection(player, bed, null) != null
                        || facing.modifySleepDirection(player, bed.above(), Direction.SOUTH) != Direction.SOUTH) {
                    throw new AssertionError("Wrong chained sleeping direction");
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
            context.runOnClient(ScreenChecks::run);
            ClientKeyChecks.run(context);
            ItemClientChecks.run(context, world);
            liquid = FluidClientChecks.place(context, world);
            GetterClientChecks.verify(context, world);
            dial = SwitchChecks.place(context, world);
            int preparations = dev.tests.RenderProbe.preparations();
            context.runOnClient(ClientPackChecks::verify);
            actor = MobRendererChecks.trackAndReload(context, world);
            RenderChecks.after(context, preparations);
            dial.afterReload(context);
            liquid.verify(context, world);
            context.runOnClient(ItemClientChecks::afterReload);
            context.runOnClient(ClientPackChecks::verify);
            MenuClientChecks.run(context, world);
            context.runOnClient(BlockAssetChecks::afterReload);
            context.runOnClient(FluidClientChecks::afterReload);
            world.getServer().runOnServer(GameRuleTest::request);
            context.runOnClient(client -> DimensionChecks.climate(client.level));
            world.getServer().runOnServer(DimensionChecks::store);
            inventory = ItemClientChecks.pickUp(context, world);
            components = ComponentChecks.store(context, world);
            world.getServer().runOnServer(game -> AttachmentTest.verify(
                game.getPlayerList().getPlayers().getFirst(), 1, false, true));
            context.runOnClient(client -> AttachmentTest.verify(client.player, null, null, null));
        }
        context.waitFor(client -> client.player == null && client.level == null);
        try (var world = save.open()) {
            world.getConnection().waitForChunksRender();
            components.verify(context, world);
            inventory.verify(context, world);
            world.getServer().runOnServer(game -> AttachmentTest.verify(
                game.getPlayerList().getPlayers().getFirst(), 2, false, true));
            context.runOnClient(client -> AttachmentTest.verify(client.player, null, null, null));
            world.getServer().runOnServer(GameRuleTest::saved);
            context.runOnClient(client -> DimensionChecks.climate(client.level));
            world.getServer().runOnServer(DimensionChecks::reopen);
            context.runOnClient(ClientPackChecks::verify);
            MobRendererChecks.reconnected(context, world, actor);
            dial.toggle(context, world, true);
            liquid.verify(context, world);
            context.runOnClient(BlockAssetChecks::afterReload);
            context.runOnClient(FluidClientChecks::afterReload);
        }
    }
}
