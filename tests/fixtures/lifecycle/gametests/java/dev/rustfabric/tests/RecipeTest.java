package dev.rustfabric.tests;

import java.util.List;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.advancements.AdvancementType;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.tags.TagKey;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.crafting.CraftingInput;
import net.minecraft.world.item.crafting.RecipeType;
import net.minecraft.world.item.crafting.SingleRecipeInput;

public final class RecipeTest {
    private static Identifier id(String path) {
        return Identifier.parse("rustfabric_lifecycle:" + path);
    }

    private static ItemStack item(String path) {
        return BuiltInRegistries.ITEM.getOptional(id(path)).orElseThrow().getDefaultInstance();
    }

    @GameTest
    public void generatedRecipes(GameTestHelper test) {
        var level = test.getLevel();
        var manager = level.recipeAccess();
        var gem = item("gem");
        var plain = item("plain");
        var gems = TagKey.create(Registries.ITEM, id("gems"));
        var tagged = TagKey.create(Registries.BLOCK, id("bricks"));
        test.assertTrue(gem.is(gems) && plain.is(gems) && !item("tool").is(gems), "Generated item tag");
        test.assertTrue(BuiltInRegistries.BLOCK.getOptional(id("beacon_brick")).orElseThrow()
            .defaultBlockState().is(tagged), "Generated block tag");

        var stick = new ItemStack(Items.STICK);
        var pattern = CraftingInput.of(2, 2, List.of(gem, plain, ItemStack.EMPTY, stick));
        var shaped = manager.getRecipeFor(RecipeType.CRAFTING, pattern, level).orElseThrow();
        var tool = shaped.value().assemble(pattern);
        test.assertTrue(shaped.id().identifier().equals(id("make_tool")) && tool.is(item("tool").getItem())
            && tool.getMaxDamage() == 300, "Generated shaped recipe with a tag");
        var wrong = CraftingInput.of(2, 2, List.of(gem, stick, ItemStack.EMPTY, plain));
        test.assertTrue(!shaped.value().matches(wrong, level), "Shaped recipe must keep its layout");

        var unordered = CraftingInput.of(1, 2, List.of(new ItemStack(Items.QUARTZ), gem));
        var shapeless = manager.getRecipeFor(RecipeType.CRAFTING, unordered, level).orElseThrow();
        var bricks = shapeless.value().assemble(unordered);
        test.assertTrue(shapeless.id().identifier().equals(id("press_brick"))
            && bricks.is(item("beacon_brick").getItem()) && bricks.getCount() == 2, "Shapeless result");

        var raw = new SingleRecipeInput(plain);
        var cooked = manager.getRecipeFor(RecipeType.SMELTING, raw, level).orElseThrow();
        test.assertTrue(cooked.id().identifier().equals(id("smelt_gem"))
            && cooked.value().assemble(raw).is(gem.getItem()), "Smelting result");
        var cube = new SingleRecipeInput(item("beacon_brick"));
        var cut = manager.getRecipeFor(RecipeType.STONECUTTING, cube, level).orElseThrow();
        test.assertTrue(cut.id().identifier().equals(id("cut_brick"))
            && cut.value().assemble(cube).is(plain.getItem()), "Stonecutting result");

        var unlock = id("recipes/misc/make_tool");
        test.assertTrue(level.getServer().getAdvancements().get(unlock) != null, "Recipe unlock advancement");
        test.assertTrue(manager.byKey(ResourceKey.create(Registries.RECIPE, id("unreachable"))).isEmpty(),
            "Dead code must not generate recipes");
        var advancements = level.getServer().getAdvancements();
        var triggers = advancements.get(id("triggers"));
        test.assertTrue(triggers != null && triggers.value().criteria().size() == 6,
            "Installed criteria without a loaded optional mod");
        var collector = advancements.get(id("collector")).value();
        var display = collector.display().orElseThrow();
        test.assertTrue(display.title().getString().equals("Collector")
            && display.type() == AdvancementType.GOAL && !display.showToast() && !display.announceToChat()
            && collector.rewards().experience() == 5, "Advancement display and reward");
        test.assertTrue(advancements.get(id("absent")) == null
            && advancements.get(id("recipes/misc/absent")) == null
            && manager.byKey(ResourceKey.create(Registries.RECIPE, id("absent"))).isEmpty(),
            "Resource conditions must apply to recipes, unlocks and advancements");
        test.assertTrue(advancements.get(id("unreachable")) == null, "Unused advancement");
        test.succeed();
    }
}
