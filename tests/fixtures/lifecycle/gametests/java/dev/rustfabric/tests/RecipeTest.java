package dev.rustfabric.tests;

import java.util.List;
import java.util.Set;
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
import net.minecraft.world.level.storage.loot.LootParams;
import net.minecraft.world.level.storage.loot.LootTable;
import net.minecraft.world.level.storage.loot.parameters.LootContextParamSets;
import net.minecraft.world.level.storage.loot.parameters.LootContextParams;
import net.minecraft.world.phys.Vec3;

public final class RecipeTest {
    private static Identifier id(String path) {
        return Identifier.parse("rustfabric_lifecycle:" + path);
    }

    private static ItemStack item(String path) {
        return BuiltInRegistries.ITEM.getOptional(id(path)).orElseThrow().getDefaultInstance();
    }

    private static CraftingInput pair(ItemStack a, ItemStack b) {
        return CraftingInput.of(2, 1, List.of(a, b));
    }

    private static void callbackData(GameTestHelper test) {
        var level = test.getLevel();
        var server = level.getServer();
        var probe = id("callback_probe");
        var advancement = server.getAdvancements().get(probe).value();
        var expected = Set.of("keep");
        test.assertTrue(advancement.criteria().keySet().equals(expected)
            && advancement.requirements().names().equals(expected)
            && advancement.sendsTelemetryEvent(),
            "Replacement removes one criterion and MODIFY sees the replacement");
        var key = ResourceKey.create(Registries.LOOT_TABLE, probe);
        var table = server.reloadableRegistries().getLootTable(key);
        var params = new LootParams.Builder(level).create(LootContextParamSets.EMPTY);
        for (int draw = 0; draw < 2; draw++) {
            var drops = table.getRandomItems(params);
            test.assertTrue(drops.size() == 2 && drops.get(0) != drops.get(1),
                "MODIFY_DROPS returns two separate stacks on each roll");
            for (var stack : drops) {
                test.assertTrue(stack.is(Items.AMETHYST_SHARD) && stack.getCount() == 3,
                    "A later Rust listener sees and mutates the split result");
            }
        }
    }

    private static void packOverlays(GameTestHelper test) {
        var resources = test.getLevel().getServer().getResourceManager();
        try (var value = resources.openAsReader(id("overlay_probe/value.txt"))) {
            test.assertTrue("active".equals(value.readLine()), "Matched overlay replaces base data");
        } catch (java.io.IOException failure) {
            throw new java.io.UncheckedIOException(failure);
        }
        test.assertTrue(resources.getResource(id("overlay_probe/hidden.txt")).isEmpty(),
            "Unmatched overlay keeps its data hidden");
    }

    private static void generatedLoot(GameTestHelper test) {
        var level = test.getLevel();
        var tables = level.getServer().reloadableRegistries();
        var empty = new LootParams.Builder(level).create(LootContextParamSets.EMPTY);
        var bonus = tables.getLootTable(ResourceKey.create(Registries.LOOT_TABLE, id("bonus")));
        var reward = bonus.getRandomItems(empty);
        test.assertTrue(reward.size() == 1 && reward.get(0).is(Items.QUARTZ)
            && reward.get(0).getCount() == 5, "Parameterless table with a fixed count");
        var suppressed = tables.getLootTable(ResourceKey.create(Registries.LOOT_TABLE, id("suppressed")));
        test.assertTrue(suppressed == LootTable.EMPTY, "Conditionally suppressed loot");

        var table = tables.getLootTable(ResourceKey.create(Registries.LOOT_TABLE, id("chests/relics")));
        test.assertTrue(table.getParamSet() == LootContextParamSets.CHEST, "Chest loot context");
        var chest = new LootParams.Builder(level).withParameter(LootContextParams.ORIGIN, Vec3.ZERO)
            .create(LootContextParamSets.CHEST);
        var gem = item("gem").getItem();
        boolean gems = false;
        boolean emeralds = false;
        boolean few = false;
        boolean many = false;
        // Fixed, distinct seeds keep the draws independent of the test world's seed.
        for (long sample = 1; sample <= 32; sample++) {
            var drops = table.getRandomItems(chest, sample * 0x9e3779b97f4a7c15L);
            test.assertTrue(drops.size() >= 2 && drops.size() <= 4, "Inclusive roll range");
            few |= drops.size() == 2;
            many |= drops.size() == 4;
            for (var stack : drops) {
                if (stack.is(gem)) {
                    test.assertTrue(stack.getCount() >= 2 && stack.getCount() <= 4, "Uniform item count");
                    gems = true;
                } else {
                    test.assertTrue(stack.is(Items.EMERALD) && stack.getCount() == 1, "Alternate entry");
                    emeralds = true;
                }
            }
        }
        test.assertTrue(gems && emeralds && few && many, "Both weighted entries and roll endpoints");
    }

    private static void ingredients(GameTestHelper test) {
        var level = test.getLevel();
        var manager = level.recipeAccess();
        var gem = item("gem");
        var tool = item("tool");
        tool.setDamageValue(1);
        var byTag = pair(tool, gem);
        var repair = manager.getRecipeFor(RecipeType.CRAFTING, byTag, level).orElseThrow();
        var result = repair.value().assemble(byTag);
        test.assertTrue(repair.id().identifier().equals(id("recondition")) && result.is(tool.getItem())
            && result.getDamageValue() == 0, "Component-aware shapeless recipe");
        test.assertTrue(repair.value().matches(pair(new ItemStack(Items.EMERALD), tool), level),
            "Second alternative in reverse order");
        test.assertTrue(!repair.value().matches(pair(item("plain"), tool), level)
            && !repair.value().matches(pair(item("tool"), gem), level), "Excluded tag member and pristine tool");
        tool.setDamageValue(2);
        test.assertTrue(!repair.value().matches(pair(tool, gem), level), "Current damage must match exactly");
        var flint = new ItemStack(Items.FLINT);
        var cut = pair(gem, flint);
        var chisel = manager.getRecipeFor(RecipeType.CRAFTING, cut, level).orElseThrow();
        test.assertTrue(chisel.id().identifier().equals(id("chiseling"))
            && chisel.value().assemble(cut).is(Items.QUARTZ)
            && chisel.value().matches(pair(gem, new ItemStack(Items.AMETHYST_SHARD)), level),
            "Shaped recipe accepts both alternatives");
        test.assertTrue(!chisel.value().matches(pair(item("plain"), flint), level)
            && !chisel.value().matches(pair(gem, new ItemStack(Items.STICK)), level),
            "Reject a partial intersection and an unrelated ingredient");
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
        test.assertTrue(level.getServer().getAdvancements().get(unlock) != null, "Enabled feature, item, generated tag and negated dependency allow the unlock");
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
            "Missing item, tag and dependency must suppress recipes, unlocks and advancements");
        test.assertTrue(advancements.get(id("unreachable")) == null, "Unused advancement");
        ingredients(test);
        generatedLoot(test);
        packOverlays(test);
        BuiltinPackChecks.verify(test.getLevel().getServer());
        callbackData(test);
        test.succeed();
    }
}
