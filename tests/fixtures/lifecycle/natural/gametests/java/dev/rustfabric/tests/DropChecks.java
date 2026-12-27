package dev.rustfabric.tests;

import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.fabric.api.event.player.PlayerBlockBreakEvents;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.tags.BlockTags;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.crafting.RecipeType;
import net.minecraft.world.item.crafting.SingleRecipeInput;
import net.minecraft.world.item.enchantment.Enchantments;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.gamerules.GameRules;
import net.minecraft.world.phys.AABB;

final class DropChecks {
    private static Identifier id(String path) {
        return Identifier.parse("rustfabric_lifecycle:" + path);
    }

    static void priority(GameTestHelper test) {
        var level = test.getLevel();
        var server = level.getServer();
        var pack = "file/rf-priority";
        var path = id("recipe/cut_brick.json");
        var resources = server.getResourceManager();
        test.assertTrue(server.getPackRepository().getSelectedIds().contains(pack)
            && resources.getResourceStack(path).size() >= 2
            && resources.getResource(path).orElseThrow().sourcePackId().equals(pack),
            "Expected the world data pack to override the generated recipe");
        var brick = BuiltInRegistries.ITEM.getOptional(id("beacon_brick")).orElseThrow();
        var gem = BuiltInRegistries.ITEM.getOptional(id("gem")).orElseThrow();
        var input = new SingleRecipeInput(brick.getDefaultInstance());
        var recipe = level.recipeAccess().getRecipeFor(RecipeType.STONECUTTING, input, level).orElseThrow();
        var output = recipe.value().assemble(input);
        test.assertTrue(recipe.id().identifier().equals(id("cut_brick"))
            && output.is(gem) && output.getCount() == 3, "Stonecutting must use the higher priority recipe");
    }

    private static List<ItemEntity> dropped(ServerLevel level, BlockPos site) {
        return level.getEntitiesOfClass(ItemEntity.class, new AABB(site).inflate(0.25), ItemEntity::isAlive);
    }

    static void check(GameTestHelper test, ServerPlayer player, BlockPos site) {
        priority(test);
        var level = test.getLevel();
        var original = level.getBlockState(site);
        test.assertTrue(original.isAir() && dropped(level, site).isEmpty(), "Empty trial site");
        var block = BuiltInRegistries.BLOCK.getOptional(id("beacon_brick")).orElseThrow();
        var gem = BuiltInRegistries.ITEM.getOptional(id("gem")).orElseThrow();
        var rules = level.getGameRules();
        var originalDrops = rules.get(GameRules.BLOCK_DROPS);
        var uuid = player.getUUID();
        var veto = new AtomicBoolean(true);
        var reached = new AtomicInteger();
        // A separate mod adds both listeners after the Rust listener. Keep
        // only the immutable position and UUID, never the player or world.
        PlayerBlockBreakEvents.BEFORE.register((world, actor, pos, state, entity) ->
            !veto.get() || !actor.getUUID().equals(uuid) || !pos.equals(site));
        PlayerBlockBreakEvents.BEFORE.register((world, actor, pos, state, entity) -> {
            if (actor.getUUID().equals(uuid) && pos.equals(site)) reached.incrementAndGet();
            return true;
        });
        try {
            rules.set(GameRules.BLOCK_DROPS, true, level.getServer());
            player.setGameMode(GameType.SURVIVAL);
            player.snapTo(site.getX() + 0.5, site.getY(), site.getZ() + 2.5, 0, 0);
            var state = block.defaultBlockState();
            test.assertTrue(state.requiresCorrectToolForDrops() && state.is(BlockTags.MINEABLE_WITH_PICKAXE)
                && state.is(BlockTags.NEEDS_IRON_TOOL) && !state.is(BlockTags.MINEABLE_WITH_AXE)
                && !state.is(BlockTags.NEEDS_DIAMOND_TOOL), "Installed mining tags and harvest check");
            var iron = new ItemStack(Items.IRON_PICKAXE);
            test.assertTrue(iron.isCorrectToolForDrops(state), "Iron pickaxe reaches the minimum tier");
            player.setItemInHand(InteractionHand.MAIN_HAND, iron);
            level.setBlockAndUpdate(site, state);
            player.gameMode.destroyBlock(site);
            test.assertTrue(level.getBlockState(site).is(block) && reached.get() == 0
                && dropped(level, site).isEmpty(), "Foreign veto must stop listeners and suppress drops");
            veto.set(false);
            test.assertTrue(player.gameMode.destroyBlock(site) && level.isEmptyBlock(site)
                && reached.get() == 1, "Allow an actual survival block break");
            var drops = dropped(level, site);
            test.assertTrue(drops.size() == 1 && drops.getFirst().getItem().is(gem)
                && drops.getFirst().getItem().getCount() == 2, "Expected two gems");
            drops.getFirst().discard();

            for (var wrong : List.of(ItemStack.EMPTY, new ItemStack(Items.DIAMOND_AXE),
                new ItemStack(Items.STONE_PICKAXE), new ItemStack(Items.COPPER_PICKAXE))) {
                player.setItemInHand(InteractionHand.MAIN_HAND, wrong);
                level.setBlockAndUpdate(site, state);
                test.assertTrue(!player.hasCorrectToolForDrops(state) && player.gameMode.destroyBlock(site)
                    && level.isEmptyBlock(site) && dropped(level, site).isEmpty(), "Wrong tool or tier: " + wrong);
            }
            var tool = new ItemStack(Items.DIAMOND_PICKAXE);
            tool.enchant(level.registryAccess().lookupOrThrow(Registries.ENCHANTMENT)
                .getOrThrow(Enchantments.SILK_TOUCH), 1);
            player.setItemInHand(InteractionHand.MAIN_HAND, tool);
            level.setBlockAndUpdate(site, block.defaultBlockState());
            test.assertTrue(player.gameMode.destroyBlock(site), "Silk Touch block break");
            var silk = dropped(level, site);
            test.assertTrue(silk.size() == 1 && silk.getFirst().getItem().is(block.asItem())
                && silk.getFirst().getItem().getCount() == 1, "Silk Touch must drop the block");
            silk.getFirst().discard();

            player.setGameMode(GameType.CREATIVE);
            player.setItemInHand(InteractionHand.MAIN_HAND, ItemStack.EMPTY);
            level.setBlockAndUpdate(site, block.defaultBlockState());
            test.assertTrue(player.gameMode.destroyBlock(site) && dropped(level, site).isEmpty(),
                "Creative block break must not drop items");
        } finally {
            veto.set(false);
            dropped(level, site).forEach(ItemEntity::discard);
            level.setBlockAndUpdate(site, original);
            rules.set(GameRules.BLOCK_DROPS, originalDrops, level.getServer());
        }
    }
}
