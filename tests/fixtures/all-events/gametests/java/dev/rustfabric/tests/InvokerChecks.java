package dev.rustfabric.tests;

import java.time.Instant;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents;
import net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents;
import net.fabricmc.fabric.api.client.particle.v1.ParticleRenderEvents;
import net.fabricmc.fabric.api.client.recipe.v1.sync.ClientRecipeSynchronizedEvent;
import net.fabricmc.fabric.api.client.rendering.v1.ClientTooltipComponentCallback;
import net.fabricmc.fabric.api.client.rendering.v1.LivingEntityFeatureRenderEvents;
import net.fabricmc.fabric.api.entity.event.v1.EntityElytraEvents;
import net.fabricmc.fabric.api.entity.event.v1.EntitySleepEvents;
import net.fabricmc.fabric.api.event.client.player.ClientHotbarScrollEvents;
import net.fabricmc.fabric.api.event.client.player.ClientPlayerBlockBreakEvents;
import net.fabricmc.fabric.api.event.client.player.ClientPreAttackCallback;
import net.fabricmc.fabric.api.event.player.AttackBlockCallback;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
import net.fabricmc.fabric.api.event.player.BlockEvents;
import net.fabricmc.fabric.api.event.player.ItemEvents;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.fabricmc.fabric.api.event.player.UseEntityCallback;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.fabricmc.fabric.api.recipe.v1.FabricRecipeAccess;
import net.fabricmc.fabric.api.util.EventResult;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.core.Direction;
import net.minecraft.network.chat.ChatType;
import net.minecraft.network.chat.Component;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.inventory.tooltip.TooltipComponent;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.EntityHitResult;
import net.minecraft.world.phys.Vec3;

/** Isolated public invokers. No input is sent to the server or placed into the world. */
final class InvokerChecks {
    private static final ThreadLocal<List<Integer>> RECORDING = new ThreadLocal<>();

    static void enter(int id) {
        var ids = RECORDING.get();
        if (ids != null) ids.add(id);
    }

    static void probe(String group, int count, Runnable action) {
        var ids = new ArrayList<Integer>();
        if (RECORDING.get() != null) throw new AssertionError("Nested probe");
        RECORDING.set(ids);
        try {
            action.run();
        } finally {
            RECORDING.remove();
        }
        if (ids.size() != count || new HashSet<>(ids).size() != count) {
            throw new AssertionError(group + " expected " + count + " distinct native calls, got " + ids);
        }
        System.out.println("RUST_FABRIC_INVOKERS " + group + " " + ids);
    }

    static void run(Minecraft game) {
        var player = game.player;
        if (!game.isSameThread() || player == null || game.level == null) throw new AssertionError();
        probe("client-queries", 4, () -> {
            var ground = player.blockPosition().below();
            require(ParticleRenderEvents.ALLOW_TERRAIN_PARTICLE_TINT.invoker()
                    .allowTerrainParticleTint(game.level.getBlockState(ground), game.level, ground));
            require(LivingEntityFeatureRenderEvents.ALLOW_CAPE_RENDER.invoker()
                    .allowCapeRender(new AvatarRenderState()));
            require(ClientTooltipComponentCallback.EVENT.invoker()
                    .getClientComponent(new TooltipComponent() {}) == null);
            var recipes = ((FabricRecipeAccess) game.level.recipeAccess()).getSynchronizedRecipes();
            ClientRecipeSynchronizedEvent.EVENT.invoker().onRecipesSynchronized(game, recipes);
        });
        probe("malformed", 2, () -> {
            // Java accepts this text. Only listeners registered for raw UTF-16 may handle it.
            String invalid = "trailing \ud800";
            require(ClientSendMessageEvents.MODIFY_CHAT.invoker().modifySendChatMessage(invalid) == invalid);
            require(ClientSendMessageEvents.MODIFY_COMMAND.invoker().modifySendCommandMessage(invalid) == invalid);
        });
        probe("messages", 24, () -> messages(player));
        probe("interactions", 14, () -> interact(game, player));
        probe("sleep", 12, () -> sleep(player));
        System.out.println("RUST_FABRIC_INVOKERS_END");
    }

    private static void require(boolean condition) {
        if (!condition) throw new AssertionError("Neutral subscriber changed the result");
    }

    private static void messages(LocalPlayer player) {
        String raw = "emoji \ud83e\udd80 and NUL \0";
        require(ClientSendMessageEvents.ALLOW_CHAT.invoker().allowSendChatMessage(raw));
        require(ClientSendMessageEvents.ALLOW_COMMAND.invoker().allowSendCommandMessage(raw));
        require(ClientSendMessageEvents.MODIFY_CHAT.invoker().modifySendChatMessage(raw) == raw);
        require(ClientSendMessageEvents.MODIFY_COMMAND.invoker().modifySendCommandMessage(raw) == raw);
        ClientSendMessageEvents.CHAT.invoker().onSendChatMessage(raw);
        ClientSendMessageEvents.COMMAND.invoker().onSendCommandMessage(raw);
        ClientSendMessageEvents.CHAT_CANCELED.invoker().onSendChatMessageCanceled(raw);
        ClientSendMessageEvents.COMMAND_CANCELED.invoker().onSendCommandMessageCanceled(raw);

        var text = Component.literal("Status").append(Component.literal(" detail").withColor(0x123456));
        var bound = ChatType.bind(ChatType.CHAT, player);
        require(ClientReceiveMessageEvents.ALLOW_CHAT.invoker().allowReceiveChatMessage(
                text, null, null, bound, Instant.EPOCH));
        ClientReceiveMessageEvents.CHAT.invoker().onReceiveChatMessage(
                text, null, player.getGameProfile(), bound, Instant.EPOCH);
        ClientReceiveMessageEvents.CHAT_CANCELED.invoker().onReceiveChatMessageCanceled(
                text, null, null, bound, Instant.EPOCH);

        require(ClientReceiveMessageEvents.ALLOW_GAME.invoker().allowReceiveGameMessage(text, true));
        require(ClientReceiveMessageEvents.MODIFY_GAME.invoker().modifyReceivedGameMessage(text, true) == text);
        ClientReceiveMessageEvents.GAME.invoker().onReceiveGameMessage(text, true);
        ClientReceiveMessageEvents.GAME_CANCELED.invoker().onReceiveGameMessageCanceled(text, true);
        require(ClientReceiveMessageEvents.ALLOW_TITLE.invoker().allowReceiveTitle(text));
        require(ClientReceiveMessageEvents.MODIFY_TITLE.invoker().modifyReceivedTitle(text) == text);
        ClientReceiveMessageEvents.TITLE.invoker().onReceiveTitle(text);
        ClientReceiveMessageEvents.TITLE_CANCELED.invoker().onReceiveTitleCanceled(text);
        require(ClientReceiveMessageEvents.ALLOW_SUBTITLE.invoker().allowReceiveSubtitle(text));
        require(ClientReceiveMessageEvents.MODIFY_SUBTITLE.invoker().modifyReceivedSubtitle(text) == text);
        ClientReceiveMessageEvents.SUBTITLE.invoker().onReceiveSubtitle(text);
        ClientReceiveMessageEvents.SUBTITLE_CANCELED.invoker().onReceiveSubtitleCanceled(text);
        ClientReceiveMessageEvents.CLEAR_TITLES.invoker().onClearTitles(true);
    }

    private static void interact(Minecraft game, LocalPlayer player) {
        var inventory = player.getInventory();
        require(ClientHotbarScrollEvents.ALLOW.invoker().allowScroll(inventory, 2, 4, -0.5, 1));
        ClientHotbarScrollEvents.BEFORE.invoker().beforeScroll(inventory, 2, 4, -0.5, 1);
        ClientHotbarScrollEvents.AFTER.invoker().afterScroll(inventory, 2, 4, -0.5, 1);

        var level = game.level;
        var hand = InteractionHand.MAIN_HAND;
        var pos = player.blockPosition().below();
        var state = level.getBlockState(pos);
        var hit = new BlockHitResult(player.position(), Direction.UP, pos, false);
        require(!ClientPreAttackCallback.EVENT.invoker().onClientPlayerPreAttack(game, player, 1));
        require(AttackBlockCallback.EVENT.invoker().interact(player, level, hand, pos, Direction.UP)
                == InteractionResult.PASS);
        require(AttackEntityCallback.EVENT.invoker().interact(player, level, hand, player, null)
                == InteractionResult.PASS);
        require(UseBlockCallback.EVENT.invoker().interact(player, level, hand, hit) == InteractionResult.PASS);
        require(UseEntityCallback.EVENT.invoker().interact(player, level, hand, player, new EntityHitResult(player))
                == InteractionResult.PASS);
        require(UseItemCallback.EVENT.invoker().interact(player, level, hand) == InteractionResult.PASS);
        require(ItemEvents.USE_ON.invoker().useOn(new UseOnContext(player, hand, hit)) == null);
        require(ItemEvents.USE.invoker().use(level, player, hand) == null);
        require(BlockEvents.USE_ITEM_ON.invoker().useItemOn(player.getItemInHand(hand), state, level, pos, player, hand, hit) == null);
        require(BlockEvents.USE_WITHOUT_ITEM.invoker().useWithoutItem(state, level, pos, player, hit) == null);

        ClientPlayerBlockBreakEvents.AFTER.invoker().afterBlockBreak(level, player, pos, state);
    }

    private static void sleep(LocalPlayer player) {
        require(EntityElytraEvents.ALLOW.invoker().allowElytraFlight(player));
        require(!EntityElytraEvents.CUSTOM.invoker().useCustomElytra(player, false));
        var bed = player.blockPosition();
        var state = Blocks.STRAW_BED.defaultBlockState();
        require(EntitySleepEvents.ALLOW_SLEEPING.invoker().allowSleep(player, bed) == null);
        require(EntitySleepEvents.ALLOW_BED.invoker().allowBed(player, bed, state, false) == EventResult.PASS);
        require(EntitySleepEvents.ALLOW_NEARBY_MONSTERS.invoker().allowNearbyMonsters(player, bed, true) == EventResult.PASS);
        require(EntitySleepEvents.ALLOW_RESETTING_TIME.invoker().allowResettingTime(player));
        require(EntitySleepEvents.ALLOW_SETTING_SPAWN.invoker().allowSettingSpawn(player, bed));
        require(!EntitySleepEvents.SET_BED_OCCUPATION_STATE.invoker().setBedOccupationState(player, bed, state, false));
        require(EntitySleepEvents.MODIFY_SLEEPING_DIRECTION.invoker().modifySleepDirection(player, bed, null) == null);
        var wake = new Vec3(-0.0, 62.25, 1.5);
        require(EntitySleepEvents.MODIFY_WAKE_UP_POSITION.invoker().modifyWakeUpPosition(player, bed, state, wake) == wake);
        EntitySleepEvents.START_SLEEPING.invoker().onStartSleeping(player, bed);
        EntitySleepEvents.STOP_SLEEPING.invoker().onStopSleeping(player, bed);
    }
}
