package dev.rustfabric.tests;

import java.util.ArrayList;
import java.util.UUID;
import net.fabricmc.fabric.api.creativetab.v1.CreativeModeTabEvents;
import net.fabricmc.fabric.api.creativetab.v1.FabricCreativeModeTabOutput;
import net.fabricmc.fabric.api.entity.event.v1.ServerPlayerEvents;
import net.fabricmc.fabric.api.event.player.PlayerPickItemEvents;
import net.fabricmc.fabric.api.item.v1.EnchantingContext;
import net.fabricmc.fabric.api.item.v1.EnchantmentEvents;
import net.fabricmc.fabric.api.item.v1.ItemClickBehaviorCallback;
import net.fabricmc.fabric.api.message.v1.ServerMessageEvents;
import net.fabricmc.fabric.api.permission.v1.PermissionContext;
import net.fabricmc.fabric.api.permission.v1.PermissionNode;
import net.fabricmc.fabric.api.transfer.v1.context.ContainerItemContext;
import net.fabricmc.fabric.api.transfer.v1.fluid.FluidStorage;
import net.fabricmc.fabric.api.util.EventResult;
import net.fabricmc.fabric.api.util.TriState;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.network.chat.ChatType;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.PlayerChatMessage;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.entity.SlotAccess;
import net.minecraft.world.inventory.ClickAction;
import net.minecraft.world.inventory.Slot;
import net.minecraft.world.item.CreativeModeTab;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.enchantment.Enchantments;

/** Probe neutral public invokers and lookup paths. Never send a chat message or damage the player. */
final class ServerInvokerChecks {
    static void run(MinecraftServer server) {
        if (!server.isSameThread()) throw new AssertionError("Server checks off the game thread");
        var player = server.getPlayerList().getPlayers().getFirst();
        InvokerChecks.probe("server-messages", 5, () -> messages(server, player));
        InvokerChecks.probe("server-items", 5, () -> items(player));
        InvokerChecks.probe("server-lookups", 4, () -> lookups(server));
        InvokerChecks.probe("server-player", 1, () -> {
            // The legacy event is still published independently of the general living-entity one.
            @SuppressWarnings("deprecation")
            boolean permitted = ServerPlayerEvents.ALLOW_DEATH.invoker()
                    .allowDeath(player, player.damageSources().generic(), 100);
            require(permitted && player.isAlive());
        });
    }

    private static void messages(MinecraftServer server, ServerPlayer player) {
        var text = Component.literal("test").append(Component.literal(" extra").withColor(0x123456));
        var bound = ChatType.bind(ChatType.CHAT, player);
        var source = player.createCommandSourceStack();
        var message = PlayerChatMessage.system("test");
        require(server.getChatDecorator().decorate(player, text) == text);
        require(ServerMessageEvents.ALLOW_CHAT_MESSAGE.invoker().allowChatMessage(message, player, bound));
        ServerMessageEvents.CHAT_MESSAGE.invoker().onChatMessage(message, player, bound);
        require(ServerMessageEvents.ALLOW_COMMAND_MESSAGE.invoker().allowCommandMessage(message, source, bound));
        ServerMessageEvents.COMMAND_MESSAGE.invoker().onCommandMessage(message, source, bound);
    }

    private static void items(ServerPlayer player) {
        var level = player.level();
        var pos = player.blockPosition().below();
        require(PlayerPickItemEvents.BLOCK.invoker()
                .onPickItemFromBlock(player, pos, level.getBlockState(pos), false) == null);
        require(PlayerPickItemEvents.ENTITY.invoker().onPickItemFromEntity(player, player, true) == null);

        var slot = new Slot(player.getInventory(), 12, 0, 0, Slot.Section.INVENTORY);
        var cursor = SlotAccess.forEquipmentSlot(player, EquipmentSlot.OFFHAND, stack -> false);
        require(ItemClickBehaviorCallback.EVENT.invoker().onItemClickBehavior(slot.getItem(), slot,
                cursor.get(), cursor, ClickAction.PRIMARY, player) == EventResult.PASS);
        var sharpness = level.registryAccess().lookupOrThrow(Registries.ENCHANTMENT).getOrThrow(Enchantments.SHARPNESS);
        require(EnchantmentEvents.ALLOW_ENCHANTING.invoker()
                .allowEnchanting(sharpness, ItemStack.EMPTY, EnchantingContext.ACCEPTABLE) == TriState.DEFAULT);

        var tab = BuiltInRegistries.CREATIVE_MODE_TAB
                .getOptional(Identifier.parse("minecraft:tools_and_utilities")).orElseThrow();
        var params = new CreativeModeTab.ItemDisplayParameters(level.enabledFeatures(), true, level.registryAccess());
        var display = new ArrayList<ItemStack>();
        var search = new ArrayList<ItemStack>();
        CreativeModeTabEvents.MODIFY_OUTPUT_ALL.invoker()
                .modifyOutput(tab, new FabricCreativeModeTabOutput(params, display, search));
        require(display.isEmpty() && search.isEmpty());
    }

    private static void lookups(MinecraftServer server) {
        var id = UUID.fromString("3490b8b2-2e81-42d7-b88e-d42fa8083329");
        var subject = PermissionContext.offlinePlayer(id, server).getNow(null);
        require(subject != null && subject.checkPermission(PermissionNode.of("probe", "unassigned")) == null);
        var context = ContainerItemContext.withConstant(new ItemStack(Items.AMETHYST_SHARD));
        require(context.find(FluidStorage.ITEM) == null);
    }

    private static void require(boolean ok) {
        if (!ok) throw new AssertionError("Neutral server subscriber changed the result");
    }
}
