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
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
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
        var cursor = SlotAccess.forListElement(java.util.List.of(held), 0);
        var click = ItemClickBehaviorCallback.EVENT.invoker();
        test.assertTrue(click.onItemClickBehavior(slot.getItem(), slot, held, cursor, ClickAction.PRIMARY, player)
            == EventResult.DENY, "Primary click terminates");
        test.assertTrue(slot.getItem() == held, "Slot receives exact carried stack");
        test.assertTrue(click.onItemClickBehavior(slot.getItem(), slot, held, cursor, ClickAction.SECONDARY, player)
            == EventResult.ALLOW, "Secondary click reaches the next listener");

        var enchantments = test.getLevel().registryAccess().lookupOrThrow(Registries.ENCHANTMENT);
        var sharpness = enchantments.getOrThrow(Enchantments.SHARPNESS);
        var allow = EnchantmentEvents.ALLOW_ENCHANTING.invoker();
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
        player.setItemInHand(InteractionHand.MAIN_HAND, ItemStack.EMPTY);
        test.assertTrue(block.onPickItemFromBlock(player, pos, state, true) == ItemStack.EMPTY, "Empty stack stops");
        test.succeed();
    }
}
