package dev.rustfabric.tests;

import java.util.ArrayList;
import net.fabricmc.fabric.api.creativetab.v1.CreativeModeTabEvents;
import net.fabricmc.fabric.api.creativetab.v1.FabricCreativeModeTabOutput;
import net.fabricmc.fabric.api.event.player.PlayerPickItemEvents;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.fabricmc.fabric.api.item.v1.EnchantingContext;
import net.fabricmc.fabric.api.item.v1.EnchantmentEvents;
import net.fabricmc.fabric.api.item.v1.ItemClickBehaviorCallback;
import net.fabricmc.fabric.api.util.EventResult;
import net.fabricmc.fabric.api.util.TriState;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.network.chat.Component;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.entity.SlotAccess;
import net.minecraft.world.inventory.ClickAction;
import net.minecraft.world.inventory.Slot;
import net.minecraft.world.item.CreativeModeTab;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.enchantment.Enchantments;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.Blocks;

public final class PickItemTest {
    static void decorate(net.minecraft.server.MinecraftServer server, ServerPlayer player) {
        var decorator = server.getChatDecorator();
        var styled = Component.literal("rf-leaf").withColor(0xbd7282);
        var child = Component.literal("rf-middle").append(styled);
        var root = Component.literal(player == null ? "rf-null" : "rf-player").append(child);
        if (decorator.decorate(player, root) != styled || decorator.decorate(player, child) != styled
            || decorator.decorate(player, styled) != styled || root.getSiblings().getFirst() != child) {
            throw new AssertionError("Expected the same styled leaf from ordered decoration");
        }
    }

    @GameTest
    public void decoration(GameTestHelper test) throws Exception {
        var server = test.getLevel().getServer();
        decorate(server, null);
        var offline = (ServerPlayer) test.makeMockServerPlayer(GameType.CREATIVE);
        var stale = Component.literal("rf-player").append(Component.literal("rf-middlerf-leaf"));
        if (server.getChatDecorator().decorate(offline, stale) != stale) {
            throw new AssertionError("An inactive sender entered the decoration chain");
        }
        boolean unchanged = java.util.concurrent.CompletableFuture.supplyAsync(() -> {
            var text = Component.literal("rf-null").append(Component.literal("rf-middlerf-leaf"));
            return net.fabricmc.fabric.api.message.v1.ServerMessageDecoratorEvent.EVENT.invoker()
                .decorate(null, text) == text;
        }).get(5, java.util.concurrent.TimeUnit.SECONDS);
        if (!unchanged) throw new AssertionError("Off-thread decoration must preserve the message");
        test.succeed();
    }

    @GameTest
    public void orderedTabOutput(GameTestHelper test) {
        var tab = BuiltInRegistries.CREATIVE_MODE_TAB.getOptional(Identifier.parse("minecraft:tools_and_utilities")).orElseThrow();
        var level = test.getLevel();
        var params = new CreativeModeTab.ItemDisplayParameters(level.enabledFeatures(), true, level.registryAccess());
        var display = new ArrayList<ItemStack>();
        var search = new ArrayList<ItemStack>();
        var tool = new ItemStack(Items.WOODEN_AXE);
        tool.setDamageValue(13);
        display.add(tool);
        var output = new FabricCreativeModeTabOutput(params, display, search);
        CreativeModeTabEvents.MODIFY_OUTPUT_ALL.invoker().modifyOutput(tab, output);
        test.assertTrue(display.size() == 1 && display.getFirst() == tool, "Display allows no duplicate");
        test.assertTrue(search.size() == 1 && search.getFirst() == tool, "Search receives the live stack");
        test.assertTrue(tool.getDamageValue() == 14, "Second listener saw the first listener's write");
        test.succeed();
    }

    @GameTest
    public void orderedItemDecisions(GameTestHelper test) {
        var player = (ServerPlayer) test.makeMockServerPlayer(GameType.CREATIVE);
        var slot = new Slot(player.getInventory(), 12, 0, 0, Slot.Section.INVENTORY);
        slot.set(new ItemStack(Items.EMERALD, 5));
        var held = new ItemStack(Items.APPLE, 2);
        var hovered = slot.getItem();
        var click = ItemClickBehaviorCallback.EVENT.invoker();
        player.setItemSlot(EquipmentSlot.OFFHAND, held);
        var blocked = SlotAccess.forEquipmentSlot(player, EquipmentSlot.OFFHAND, stack -> false);
        test.assertTrue(click.onItemClickBehavior(hovered, slot, held, blocked, ClickAction.PRIMARY, player)
            == EventResult.DENY, "Reject a failed cursor write");
        test.assertTrue(slot.getItem() == hovered && blocked.get() == held, "Rejection preserves both stacks");
        player.setItemSlot(EquipmentSlot.OFFHAND, ItemStack.EMPTY);
        var cursor = SlotAccess.forListElement(new ArrayList<>(java.util.List.of(held)), 0);
        test.assertTrue(click.onItemClickBehavior(slot.getItem(), slot, held, cursor, ClickAction.PRIMARY, player)
            == EventResult.DENY, "Primary click terminates");
        test.assertTrue(slot.getItem() == held && cursor.get() == hovered, "Exact stacks exchanged");
        test.assertTrue(click.onItemClickBehavior(slot.getItem(), slot, cursor.get(), cursor, ClickAction.SECONDARY, player)
            == EventResult.ALLOW, "Secondary click reaches the next listener");

        var enchantments = test.getLevel().registryAccess().lookupOrThrow(Registries.ENCHANTMENT);
        var sharpness = enchantments.getOrThrow(Enchantments.SHARPNESS);
        var allow = EnchantmentEvents.ALLOW_ENCHANTING.invoker();
        var smite = enchantments.getOrThrow(Enchantments.SMITE);
        test.assertTrue(allow.allowEnchanting(smite, held, EnchantingContext.PRIMARY)
            == TriState.DEFAULT, "Distinct enchantment bypasses both listeners");
        test.assertTrue(allow.allowEnchanting(net.minecraft.core.Holder.direct(sharpness.value()), held,
            EnchantingContext.PRIMARY) == TriState.DEFAULT, "Unregistered holder has no key");
        test.assertTrue(allow.allowEnchanting(sharpness, held, EnchantingContext.PRIMARY)
            == TriState.TRUE, "Primary enchantment stops on true");
        test.assertTrue(allow.allowEnchanting(sharpness, held, EnchantingContext.ACCEPTABLE)
            == TriState.FALSE, "Default defers to false");
        test.assertTrue(allow.allowEnchanting(sharpness, ItemStack.EMPTY, EnchantingContext.ACCEPTABLE)
            == TriState.DEFAULT, "All listeners defer");
        test.succeed();
    }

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
        var glider = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse("rustfabric_lifecycle:glider")).orElseThrow();
        var mob = test.spawn(glider, new BlockPos(1, 1, 1));
        var power = net.fabricmc.fabric.api.lookup.v1.entity.EntityApiLookup.get(
            Identifier.parse("rustfabric_lifecycle:power"), Integer.class, Direction.class);
        test.assertTrue(power.find(mob, Direction.NORTH) == mob.getId()
            && power.find(mob, null) == null && power.find(player, Direction.NORTH) == null,
            "Rust entity signal is target-specific and directional");
        var external = net.fabricmc.fabric.api.lookup.v1.entity.EntityApiLookup.get(
            Identifier.parse("rustfabric_events_test:power"), Integer.class, Direction.class);
        test.assertTrue(entity.onPickItemFromEntity(player, mob, false) == null, "External provider is absent");
        external.registerForTypes((target, side) -> side == Direction.EAST ? Integer.MAX_VALUE : null, glider);
        test.assertTrue(entity.onPickItemFromEntity(player, mob, false) == main, "Borrowed stack via both providers");
        mob.discard();
        test.assertTrue(power.find(mob, Direction.NORTH) == null, "Removed mob rejects queries");
        player.setItemInHand(InteractionHand.MAIN_HAND, ItemStack.EMPTY);
        test.assertTrue(block.onPickItemFromBlock(player, pos, state, true) == ItemStack.EMPTY, "Empty stack stops");
        test.succeed();
    }
}
