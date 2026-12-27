package dev.rustfabric.tests;

import java.util.ArrayList;
import net.fabricmc.fabric.api.creativetab.v1.CreativeModeTabEvents;
import net.fabricmc.fabric.api.creativetab.v1.FabricCreativeModeTabOutput;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.item.CreativeModeTab;
import net.minecraft.resources.ResourceKey;
import net.minecraft.core.registries.Registries;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.nbt.NbtOps;
import net.minecraft.resources.Identifier;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Rarity;
import net.minecraft.world.level.GameType;

public final class ContentTest {
    private static Item item(String path) {
        var id = Identifier.parse("rustfabric_lifecycle:" + path);
        return BuiltInRegistries.ITEM.getOptional(id).orElseThrow();
    }

    @GameTest
    public void declaredItems(GameTestHelper test) {
        var plain = item("plain");
        test.assertTrue(plain.getDescriptionId().equals("item.rustfabric_lifecycle.plain"), "Item key");
        test.assertTrue(plain.getDefaultMaxStackSize() == 64, "Default stack size");
        test.assertTrue(plain.getDefaultInstance().getRarity() == Rarity.COMMON, "Default rarity");
        var gem = item("gem");
        test.assertTrue(gem.getDefaultMaxStackSize() == 16, "Configured stack size");
        test.assertTrue(gem.getDefaultInstance().getRarity() == Rarity.RARE, "Configured rarity");
        var tool = item("tool");
        test.assertTrue(tool.getDefaultMaxStackSize() == 1, "Damageable item stack size");
        var stack = tool.getDefaultInstance();
        test.assertTrue(stack.isDamageableItem() && stack.getMaxDamage() == 300, "Configured durability");
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var inventory = player.getInventory();
        inventory.clearContent();
        test.assertTrue(inventory.add(new ItemStack(gem, 23)), "Give registered items");
        test.assertTrue(inventory.getItem(0).is(gem) && inventory.getItem(0).getCount() == 16
            && inventory.getItem(1).is(gem) && inventory.getItem(1).getCount() == 7, "Split custom stacks");
        test.assertTrue(gem.use(test.getLevel(), player, InteractionHand.MAIN_HAND)
            == InteractionResult.SUCCESS_SERVER, "Live Rust use callback");
        test.assertTrue(gem.use(test.getLevel(), player, InteractionHand.OFF_HAND)
            == InteractionResult.FAIL, "Hand-specific denial");
        player.setItemInHand(InteractionHand.MAIN_HAND, stack);
        test.assertTrue(tool.use(test.getLevel(), player, InteractionHand.MAIN_HAND)
            == InteractionResult.CONSUME, "Second callback");
        var params = new CreativeModeTab.ItemDisplayParameters(
            test.getLevel().enabledFeatures(), false, test.getLevel().registryAccess());
        var display = new ArrayList<ItemStack>();
        var search = new ArrayList<ItemStack>();
        var output = new FabricCreativeModeTabOutput(params, display, search);
        var ingredients = ResourceKey.create(Registries.CREATIVE_MODE_TAB, Identifier.parse("minecraft:ingredients"));
        CreativeModeTabEvents.modifyOutputEvent(ingredients).invoker().modifyOutput(output);
        test.assertTrue(display.stream().filter(s -> s.is(gem)).count() == 1
            && search.stream().anyMatch(s -> s.is(gem))
            && display.stream().noneMatch(s -> s.is(tool) || s.is(plain)), "Creative tab isolation");
        var ops = test.getLevel().registryAccess().createSerializationContext(NbtOps.INSTANCE);
        stack.setDamageValue(27);
        var saved = ItemStack.CODEC.encodeStart(ops, stack).getOrThrow();
        var loaded = ItemStack.CODEC.parse(ops, saved).getOrThrow();
        test.assertTrue(loaded.is(tool) && loaded.getDamageValue() == 27
            && loaded.getMaxDamage() == 300, "Save and restore the custom tool");
        test.succeed();
    }
}
