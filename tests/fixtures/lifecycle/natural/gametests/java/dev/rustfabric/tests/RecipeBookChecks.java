package dev.rustfabric.tests;

import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.atomic.AtomicReference;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.item.crafting.CraftingInput;
import net.minecraft.world.item.crafting.RecipeType;

final class RecipeBookChecks {
    private static Identifier id(String name) {
        return Identifier.parse("rustfabric_lifecycle:" + name);
    }

    private static void give(GameTestHelper test, ServerPlayer player, String name) {
        var item = BuiltInRegistries.ITEM.getOptional(id(name)).orElseThrow();
        test.assertTrue(player.addItem(item.getDefaultInstance()), "Insert item into connected player inventory");
        player.inventoryMenu.broadcastChanges();
    }

    private static void fireOdds(GameTestHelper test, boolean priority) {
        var fire = net.fabricmc.fabric.api.registry.FlammableBlockRegistry.getDefaultInstance();
        var bright = BuiltInRegistries.BLOCK.getOptional(id("bright")).orElseThrow();
        var patina = BuiltInRegistries.BLOCK.getOptional(id("patina")).orElseThrow();
        var sealed = BuiltInRegistries.BLOCK.getOptional(id("sealed")).orElseThrow();
        var active = fire.get(priority ? patina : bright);
        var inactive = fire.get(priority ? bright : patina);
        test.assertTrue(active.getIgniteOdds() == 7 && active.getBurnOdds() == 33
                && inactive.getIgniteOdds() == 0 && inactive.getBurnOdds() == 0,
            "Fire odds follow the current block tag");
        test.assertTrue(fire.get(sealed).getIgniteOdds() == 9 && fire.get(sealed).getBurnOdds() == 40,
            "Direct block odds override the tag in both packs");
    }

    private static void expectReload(GameTestHelper test, int code) {
        var signal = BuiltInRegistries.GAME_RULE.getOptional(id("reload_probe")).orElseThrow();
        Object value = test.getLevel().getServer().getGameRules().get(signal);
        test.assertTrue(Integer.valueOf(code).equals(value), "Rust data publication expected " + code + " got " + value);
    }

    private static void completed(GameTestHelper test, CompletableFuture<Void> reload, int code) {
        test.assertTrue(reload.isDone(), "Waiting for data reload");
        reload.join();
        // Fabric enqueues the end event on the server after the vanilla future completes.
        expectReload(test, code);
    }

    static void reload(GameTestHelper test) {
        var level = test.getLevel();
        var server = level.getServer();
        var old = server.getAdvancements().get(id("collector"));
        expectReload(test, 18);
        fireOdds(test, true);
        var packs = List.copyOf(server.getPackRepository().getSelectedIds());
        var lowerOnly = packs.stream().filter(id -> !id.equals("file/rf-priority")).toList();
        var reload = server.reloadResources(packs);
        var next = new AtomicReference<CompletableFuture<Void>>();
        test.startSequence()
            .thenWaitUntil(() -> completed(test, reload, 28))
            .thenExecute(() -> {
                var manager = server.getAdvancements();
                var collector = manager.get(id("collector"));
                test.assertTrue(collector != null && collector != old
                    && collector.value().rewards().experience() == 5,
                    "Resolve the advancement from the new data generation");
                test.assertTrue(manager.get(id("triggers")) != null
                    && manager.get(id("recipes/misc/make_tool")) != null
                    && manager.get(id("absent")) == null && manager.get(id("recipes/misc/absent")) == null
                    && level.recipeAccess().byKey(ResourceKey.create(Registries.RECIPE, id("absent"))).isEmpty(),
                    "Load conditions must be reevaluated on reload");
                DropChecks.priority(test);
                var gem = BuiltInRegistries.ITEM.getOptional(id("gem")).orElseThrow().getDefaultInstance();
                var tool = BuiltInRegistries.ITEM.getOptional(id("tool")).orElseThrow().getDefaultInstance();
                tool.setDamageValue(1);
                var input = CraftingInput.of(1, 2, List.of(gem, tool));
                var repair = level.recipeAccess().getRecipeFor(RecipeType.CRAFTING, input, level).orElseThrow();
                test.assertTrue(repair.id().identifier().equals(id("recondition")),
                    "Component and tag ingredients survive data reload");
                next.set(server.reloadResources(lowerOnly));
            })
            .thenWaitUntil(() -> completed(test, next.get(), -28))
            .thenExecute(() -> fireOdds(test, false))
            .thenExecute(() -> next.set(server.reloadResources(packs)))
            .thenWaitUntil(() -> completed(test, next.get(), 38))
            .thenExecute(() -> fireOdds(test, true))
            .thenExecute(() -> DropChecks.priority(test))
            .thenSucceed();
    }

    static void check(GameTestHelper test, ServerPlayer player) {
        var level = test.getLevel();
        var recipe = level.recipeAccess().byKey(ResourceKey.create(Registries.RECIPE, id("make_tool"))).orElseThrow();
        var trigger = level.getServer().getAdvancements().get(id("recipes/misc/make_tool"));
        test.assertTrue(trigger != null, "Generated advancement");
        var book = player.getRecipeBook();
        var progress = player.getAdvancements().getOrStartProgress(trigger);
        test.assertTrue(!book.contains(recipe.id()) && !progress.isDone(), "No recipe on first login");
        var collector = level.getServer().getAdvancements().get(id("collector"));
        var tracker = player.getAdvancements();
        var collected = tracker.getOrStartProgress(collector);
        var reward = level.recipeAccess().byKey(ResourceKey.create(Registries.RECIPE, id("press_brick")))
            .orElseThrow();
        give(test, player, "plain");
        test.assertTrue(!collected.getCriterion("gem").isDone() && !book.contains(reward.id()),
            "No progress for the wrong item");
        // The recipe accepts both tag members. Only gem unlocks the book entry.
        test.assertTrue(!book.contains(recipe.id()) && !progress.isDone(), "No unlock for the other tag member");
        give(test, player, "gem");
        test.assertTrue(book.contains(recipe.id()) && progress.isDone(), "Inventory grants the generated recipe");
        test.assertTrue(collected.getCriterion("gem").isDone()
            && !collected.getCriterion("alternative").isDone()
            && !collected.isDone() && !book.contains(reward.id()), "Permit is also required");
        test.assertTrue(tracker.award(collector, "permit") && collected.isDone()
            && book.contains(reward.id()) && !tracker.award(collector, "permit"),
            "Completing the second group grants the reward exactly once");
        test.assertTrue(tracker.revoke(collector, "gem") && !collected.isDone()
            && book.contains(reward.id()) && player.resetRecipes(List.of(reward)) == 1,
            "Revoking progress leaves the granted recipe intact");
        test.assertTrue(tracker.award(collector, "alternative") && collected.isDone()
            && book.contains(reward.id()) && tracker.revoke(collector, "permit") && !collected.isDone(),
            "Either alternative works, both require a permit");
        test.assertTrue(player.resetRecipes(List.of(recipe)) == 1 && !book.contains(recipe.id()),
            "Remove the granted recipe");
    }
}
