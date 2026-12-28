package dev.rustfabric.tests;

import dev.rustfabric.tests.mixin.HeroGiftAccess;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.entity.npc.villager.VillagerProfession;
import net.minecraft.world.level.storage.loot.BuiltInLootTables;
import net.minecraft.world.level.storage.loot.LootParams;
import net.minecraft.world.level.storage.loot.parameters.LootContextParamSets;
import net.minecraft.world.level.storage.loot.parameters.LootContextParams;
import dev.rustfabric.tests.mixin.FarmerCompostAccess;
import net.fabricmc.fabric.api.registry.FlammableBlockRegistry;
import net.fabricmc.fabric.api.registry.LandPathTypeRegistry;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.level.GameType;
import net.minecraft.util.RandomSource;
import net.minecraft.world.item.HoneycombItem;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.WeatheringCopper;
import net.minecraft.world.level.pathfinder.PathType;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

final class ContentRegistryChecks {
    private static Block block(String path) {
        return BuiltInRegistries.BLOCK.getOptional(Identifier.parse("rustfabric_lifecycle:" + path)).orElseThrow();
    }

    private static void check(boolean result, String message) {
        if (!result) throw new AssertionError(message);
    }

    private static void checkFamily() {
        var stages = java.util.List.of("plate", "exposed_plate", "weathered_plate", "oxidized_plate");
        for (int index = 0; index < stages.size(); index++) {
            var name = stages.get(index);
            var metal = block(name);
            var waxed = block("waxed_" + name);
            var next = index == 3 ? null : block(stages.get(index + 1));
            var previous = index == 0 ? null : block(stages.get(index - 1));
            check(WeatheringCopper.getNext(metal).orElse(null) == next
                    && WeatheringCopper.getPrevious(metal).orElse(null) == previous
                    && metal.defaultBlockState().isRandomlyTicking() == (next != null),
                "Oxidation links and random ticking of " + name);
            check(HoneycombItem.WAXABLES.get().get(metal) == waxed
                    && HoneycombItem.WAX_OFF_BY_BLOCK.get().get(waxed) == metal
                    && WeatheringCopper.getNext(waxed).isEmpty(), "Wax and scrape links of " + name);
        }
    }

    static void verify(GameTestHelper test) {
        checkFamily();
        var button = BuiltInRegistries.SOUND_EVENT.getOptional(Identifier.parse("rustfabric_lifecycle:button")).orElseThrow();
        var relay = BuiltInRegistries.SOUND_EVENT.getOptional(Identifier.parse("rustfabric_lifecycle:relay")).orElseThrow();
        check(button.fixedRange().isEmpty() && button.getRange(2) == 32 && relay.getRange(2) == 8,
            "Common variable and fixed range sound event registration");
        var level = test.getLevel();
        var pos = test.absolutePos(new BlockPos(1, 1, 1));
        var bright = block("bright");
        var patina = block("patina");
        var sealed = block("sealed");
        check(WeatheringCopper.getNext(Blocks.COPPER_BLOCK.weathering().unaffected()).orElseThrow() == Blocks.COPPER_BLOCK.weathering().exposed(),
            "Vanilla oxidation");
        check(WeatheringCopper.getNext(bright).orElseThrow() == patina
                && WeatheringCopper.getPrevious(patina).orElseThrow() == bright
                && WeatheringCopper.getNext(patina).isEmpty(), "Oxidation chain");
        check(bright.defaultBlockState().isRandomlyTicking() && !patina.defaultBlockState().isRandomlyTicking(),
            "Oxidation random tick cache");
        check(HoneycombItem.getWaxed(Blocks.COPPER_BLOCK.weathering().unaffected().defaultBlockState()).orElseThrow().is(Blocks.COPPER_BLOCK.waxed().unaffected()),
            "Vanilla wax");
        check(HoneycombItem.getWaxed(bright.defaultBlockState()).orElseThrow().is(sealed)
                && HoneycombItem.getWaxed(sealed.defaultBlockState()).isEmpty(), "Honeycomb mapping");
        var fire = FlammableBlockRegistry.getDefaultInstance();
        var frostfire = block("frostfire");
        check(frostfire instanceof net.minecraft.world.level.block.FireBlock
                && frostfire.defaultBlockState().getLightEmission() == 9, "Custom fire block factory");
        var custom = FlammableBlockRegistry.getInstance(frostfire);
        check(custom != fire && custom.get(bright).getIgniteOdds() == 12 && custom.get(bright).getBurnOdds() == 42
                && custom.get(sealed).getIgniteOdds() == 0 && custom.get(sealed).getBurnOdds() == 0
                && custom.get(Blocks.OAK_PLANKS).getIgniteOdds() == 0,
            "Custom fire table and explicit zero override have independent defaults");
        check(fire.get(bright).getIgniteOdds() == 7 && fire.get(bright).getBurnOdds() == 33
                && fire.get(patina).getIgniteOdds() == 0, "Tag members and control block");
        check(fire.get(Blocks.OAK_PLANKS).getIgniteOdds() == 5 && fire.get(Blocks.OAK_PLANKS).getBurnOdds() == 20,
            "Vanilla fire odds");
        check(fire.get(sealed).getIgniteOdds() == 9 && fire.get(sealed).getBurnOdds() == 40, "Fire odds");
        // Query real survival without ever igniting a block or scheduling fire spread.
        var support = pos.above();
        var adjacent = support.east();
        var before = level.getBlockState(support);
        check(before.isAir() && level.getBlockState(adjacent.below()).isAir(), "Empty fire control column");
        try {
            level.setBlockAndUpdate(support, bright.defaultBlockState());
            check(frostfire.defaultBlockState().canSurvive(level, adjacent),
                "A flammable neighbor supports the second fire through its tag");
            level.setBlockAndUpdate(support, sealed.defaultBlockState());
            check(!frostfire.defaultBlockState().canSurvive(level, adjacent)
                    && Blocks.FIRE.defaultBlockState().canSurvive(level, adjacent),
                "Only vanilla fire accepts the sealed neighbor");
        } finally {
            level.setBlockAndUpdate(support, before);
        }
        var farmer = FarmerCompostAccess.rustfabric$getCompostables();
        check(farmer.contains(Items.WHEAT_SEEDS) && farmer.contains(
            BuiltInRegistries.ITEM.getOptional(Identifier.parse("rustfabric_lifecycle:plain")).orElseThrow()),
            "Farmer table");
        var old = level.getBlockState(pos);
        try {
            level.setBlockAndUpdate(pos, bright.defaultBlockState());
            var random = RandomSource.create(1207L);
            for (int i = 0; i < 1024 && level.getBlockState(pos).is(bright); i++) {
                level.getBlockState(pos).randomTick(level, pos, random);
            }
            check(level.getBlockState(pos).is(patina), "Real weathering random tick");
            level.setBlockAndUpdate(pos, bright.defaultBlockState());
            var hit = new BlockHitResult(Vec3.atCenterOf(pos), Direction.UP, pos, false);
            var stack = new ItemStack(Items.HONEYCOMB, 2);
            var player = test.makeMockServerPlayer(GameType.SURVIVAL);
            var gifts = HeroGiftAccess.rustfabric$getGifts();
            var gift = gifts.get(VillagerProfession.FARMER);
            var expected = ResourceKey.create(Registries.LOOT_TABLE, Identifier.parse("rustfabric_lifecycle:gifts/farmer"));
            check(expected.equals(gift) && BuiltInLootTables.CLERIC_GIFT.equals(gifts.get(VillagerProfession.CLERIC)),
                "Farmer gift replaced without affecting the vanilla cleric");
            var params = new LootParams.Builder(level)
                .withParameter(LootContextParams.ORIGIN, Vec3.atCenterOf(pos))
                .withParameter(LootContextParams.THIS_ENTITY, player)
                .create(LootContextParamSets.GIFT);
            var drops = level.getServer().reloadableRegistries().getLootTable(gift).getRandomItems(params);
            check(drops.size() == 1 && drops.getFirst().is(Items.EMERALD), "Hero gift table resolved and rolled");
            player.setItemInHand(InteractionHand.MAIN_HAND, stack);
            var context = new UseOnContext(player, InteractionHand.MAIN_HAND, hit);
            check(Items.HONEYCOMB.useOn(context).consumesAction() && stack.getCount() == 1
                    && level.getBlockState(pos).is(sealed), "In-world honeycomb use");
            var state = level.getBlockState(pos);
            check(LandPathTypeRegistry.getPathType(state, level, pos, false) == PathType.FIRE
                && LandPathTypeRegistry.getPathType(state, level, pos, true) == PathType.FIRE_IN_NEIGHBOR
                && LandPathTypeRegistry.getPathType(Blocks.STONE.defaultBlockState(), level, pos, false) == null,
                "Land traversal and neighbor paths");
            var above = pos.above();
            var oldAbove = level.getBlockState(above);
            try {
                level.setBlockAndUpdate(above, block("chime").defaultBlockState());
                var click = new BlockHitResult(Vec3.atCenterOf(above), Direction.UP, above, false);
                check(level.getBlockState(above).useWithoutItem(level, player, click)
                        == net.minecraft.world.InteractionResult.CONSUME, "Rust registry and path reads");
            } finally {
                level.setBlockAndUpdate(above, oldAbove);
            }
            var lit = net.minecraft.world.level.block.state.properties.BlockStateProperties.LIT;
            var dark = block("dial").defaultBlockState().setValue(lit, false);
            level.setBlockAndUpdate(pos, dark);
            check(LandPathTypeRegistry.getPathType(level.getBlockState(pos), level, pos, false) == null,
                "Unlit dial delegates to the game");
            level.setBlockAndUpdate(pos, dark.setValue(lit, true));
            var hot = level.getBlockState(pos);
            check(LandPathTypeRegistry.getPathType(hot, level, pos, false) == PathType.FIRE
                    && LandPathTypeRegistry.getPathType(hot, level, pos, true) == PathType.FIRE_IN_NEIGHBOR,
                "Dynamic callback reads the changed state and neighbor flag");
            var chime = block("chime").defaultBlockState();
            var bottom = new BlockPos(pos.getX(), level.getMinY(), pos.getZ());
            check(LandPathTypeRegistry.getPathType(chime, level, bottom, false) == PathType.BLOCKED
                    && LandPathTypeRegistry.getPathType(chime, level, bottom.above(), false) == null,
                "Second callback has its own slot and receives the position and world bounds");
            level.setBlockAndUpdate(pos, block("oxidized_plate").defaultBlockState());
            var plate = block("waxed_oxidized_plate");
            check(Items.HONEYCOMB.useOn(context).consumesAction() && stack.isEmpty()
                    && level.getBlockState(pos).is(plate), "Wax final stage in world");
            var cold = level.getBlockState(pos);
            check(LandPathTypeRegistry.getPathTypeProvider(plate) instanceof LandPathTypeRegistry.StaticPathTypeProvider
                    && LandPathTypeRegistry.getPathType(cold, level, pos, false) == PathType.OPEN
                    && LandPathTypeRegistry.getPathType(cold, level, pos, true) == null,
                "Static provider delegates only the unlit neighbor");
            level.setBlockAndUpdate(pos, cold.setValue(lit, true));
            var warm = level.getBlockState(pos);
            check(LandPathTypeRegistry.getPathType(warm, level, pos, false) == PathType.FIRE
                    && LandPathTypeRegistry.getPathType(warm, level, pos, true) == PathType.FIRE_IN_NEIGHBOR,
                "Static provider uses current light and neighbor flag");
        } finally {
            level.setBlockAndUpdate(pos, old);
        }
    }
}
