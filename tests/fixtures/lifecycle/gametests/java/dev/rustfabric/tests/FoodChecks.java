package dev.rustfabric.tests;

import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.GameType;

final class FoodChecks {
    private static ItemStack stack(String name) {
        var id = Identifier.parse("rustfabric_lifecycle:" + name);
        return new ItemStack(BuiltInRegistries.ITEM.getOptional(id).orElseThrow(), 2);
    }

    static void verify(GameTestHelper test) {
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var hunger = player.getFoodData();
        var roll = stack("roll");
        var mint = stack("mint");
        var hand = InteractionHand.MAIN_HAND;
        var bread = new ItemStack(Items.BREAD);
        var food = roll.get(DataComponents.FOOD);
        var sweet = mint.get(DataComponents.FOOD);
        test.assertTrue(food != null && food.nutrition() == 4 && food.saturation() == 4.0f
                && !food.canAlwaysEat() && roll.getMaxStackSize() == 16
                && roll.getUseDuration(player) == bread.getUseDuration(player),
            "Configured nutrition, saturation, stack size and vanilla eating duration");
        test.assertTrue(sweet != null && sweet.canAlwaysEat() && mint.getUseDuration(player) == 12
                && stack("gem").get(DataComponents.FOOD) == null, "Fast snack without component leakage");
        hunger.setFoodLevel(20);
        hunger.setSaturation(0);
        player.setItemInHand(hand, roll);
        var ordinary = roll.get(DataComponents.CONSUMABLE);
        test.assertTrue(ordinary != null && !ordinary.canConsume(player, roll)
                && !bread.get(DataComponents.CONSUMABLE).canConsume(player, bread),
            "Vanilla and Rust food respect a full hunger bar");
        player.setItemInHand(hand, mint);
        test.assertTrue(mint.get(DataComponents.CONSUMABLE).canConsume(player, mint),
            "Always edible at full hunger");
        var remaining = mint.finishUsingItem(test.getLevel(), player);
        test.assertTrue(remaining.getCount() == 1 && hunger.getFoodLevel() == 20
                && hunger.getSaturationLevel() == 0.5f, "A full player gains saturation and consumes one mint");
        hunger.setFoodLevel(10);
        player.setItemInHand(hand, roll);
        test.assertTrue(ordinary.canConsume(player, roll), "Hungry player can eat ordinary food");
        remaining = roll.finishUsingItem(test.getLevel(), player);
        test.assertTrue(remaining.getCount() == 1 && hunger.getFoodLevel() == 14
                && hunger.getSaturationLevel() == 4.5f, "Eating consumes one roll and restores hunger");
    }
}
