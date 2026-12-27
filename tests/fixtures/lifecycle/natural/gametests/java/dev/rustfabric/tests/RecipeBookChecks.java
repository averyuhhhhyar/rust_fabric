package dev.rustfabric.tests;

import java.util.List;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerPlayer;

final class RecipeBookChecks {
    private static Identifier id(String name) {
        return Identifier.parse("rustfabric_lifecycle:" + name);
    }

    private static void give(GameTestHelper test, ServerPlayer player, String name) {
        var item = BuiltInRegistries.ITEM.getOptional(id(name)).orElseThrow();
        test.assertTrue(player.addItem(item.getDefaultInstance()), "Insert item into connected player inventory");
        player.inventoryMenu.broadcastChanges();
    }

    static void check(GameTestHelper test, ServerPlayer player) {
        var level = test.getLevel();
        var recipe = level.recipeAccess().byKey(ResourceKey.create(Registries.RECIPE, id("make_tool"))).orElseThrow();
        var trigger = level.getServer().getAdvancements().get(id("recipes/misc/make_tool"));
        test.assertTrue(trigger != null, "Generated advancement");
        var book = player.getRecipeBook();
        var progress = player.getAdvancements().getOrStartProgress(trigger);
        test.assertTrue(!book.contains(recipe.id()) && !progress.isDone(), "No recipe on first login");
        give(test, player, "plain");
        // The recipe accepts both tag members. Only gem unlocks the book entry.
        test.assertTrue(!book.contains(recipe.id()) && !progress.isDone(), "No unlock for the other tag member");
        give(test, player, "gem");
        test.assertTrue(book.contains(recipe.id()) && progress.isDone(), "Inventory grants the generated recipe");
        test.assertTrue(player.resetRecipes(List.of(recipe)) == 1 && !book.contains(recipe.id()),
            "Remove the granted recipe");
    }
}
