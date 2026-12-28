package dev.rustfabric.tests;

import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.biome.Biomes;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.levelgen.FlatLevelSource;

/** Only touch the fixture dimension in the game's fresh test save. */
final class DimensionChecks {
    private static final ResourceKey<Level> QUARRY = key("quarry");

    private DimensionChecks() {}

    private static ResourceKey<Level> key(String name) {
        return ResourceKey.create(Registries.DIMENSION, Identifier.parse("rustfabric_lifecycle:" + name));
    }

    static ServerLevel checked(MinecraftServer server) {
        BuiltinPackChecks.verify(server);
        if (!server.isSameThread()) throw new AssertionError("Dimension test requires the server thread");
        var level = server.getLevel(QUARRY);
        if (level == null || level == server.overworld() || !level.dimension().equals(QUARRY)
                || !(level.getChunkSource().getGenerator() instanceof FlatLevelSource)
                || server.getLevel(key("unreachable_level")) != null) {
            throw new AssertionError("Incorrect dimension selection");
        }
        var bottom = marker(level).below(18);
        var dial = BuiltInRegistries.BLOCK.getOptional(Identifier.parse("rustfabric_lifecycle:dial")).orElseThrow();
        if (!level.getBlockState(bottom).is(Blocks.BEDROCK)
                || !level.getBlockState(bottom.above(1)).is(Blocks.STONE)
                || !level.getBlockState(bottom.above(14)).is(Blocks.STONE)
                || !level.getBlockState(bottom.above(15)).is(dial)
                || !level.getBiome(bottom).is(Biomes.THE_VOID)) {
            throw new AssertionError("Layer order, height, custom block or biome changed");
        }
        climate(level);
        spawns(level, bottom);
        ores(level, bottom);
        surface(level, bottom, dial);
        return level;
    }

    private static void spawns(ServerLevel level, BlockPos bottom) {
        var glider = BuiltInRegistries.ENTITY_TYPE.getOptional(
                Identifier.parse("rustfabric_lifecycle:glider")).orElseThrow();
        var fallback = BuiltInRegistries.ENTITY_TYPE.getOptional(BuiltInRegistries.ENTITY_TYPE.getDefaultKey()).orElseThrow();
        var chance = net.minecraft.world.attribute.EnvironmentAttributes.CREATURE_WORLD_GEN_SPAWN_PROBABILITY;
        var spawns = net.minecraft.world.attribute.EnvironmentAttributes.NATURAL_MOB_SPAWNS;
        var local = level.environmentAttributes().getValue(spawns, bottom);
        var cost = local.getMobSpawnCost(glider);
        var plains = level.registryAccess().lookupOrThrow(Registries.BIOME).getOrThrow(Biomes.PLAINS)
                .value().getAttributes();
        var other = plains.applyModifier(spawns, net.minecraft.world.level.biome.MobSpawnSettings.EMPTY);
        if (level.environmentAttributes().getValue(chance, bottom) != 0.0625F
                || plains.applyModifier(chance, 0.1F) != 0.1F || other.getMobSpawnCost(glider) != null
                || cost == null || cost.charge() != 0.25 || cost.energyBudget() != 2.5
                || local.getMobSpawnCost(fallback) != null) {
            throw new AssertionError("Spawn settings changed, leaked or resolved an absent key to the default type");
        }
    }

    private static void ores(ServerLevel level, BlockPos bottom) {
        var access = level.registryAccess();
        var placements = access.lookupOrThrow(Registries.PLACED_FEATURE);
        var key = Identifier.parse("rustfabric_lifecycle:gold_vein");
        var vein = placements.getOptional(key).orElseThrow();
        var plains = access.lookupOrThrow(Registries.BIOME).getOrThrow(Biomes.PLAINS).value();
        if (!level.getBiome(bottom).value().getGenerationSettings().hasFeature(vein)
                || plains.getGenerationSettings().hasFeature(vein)
                || placements.containsKey(Identifier.parse("rustfabric_lifecycle:dead_vein"))) {
            throw new AssertionError("Ore selection changed");
        }
        var chunk = level.getChunkAt(bottom);
        var test = new BlockPos.MutableBlockPos();
        boolean gold = false;
        boolean rock = false;
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                for (int dy = 2; dy <= 13; dy++) {
                    var state = chunk.getBlockState(test.set(bottom.getX() + x, bottom.getY() + dy, bottom.getZ() + z));
                    if (state.is(Blocks.RAW_GOLD_BLOCK)) gold = true;
                    else if (state.is(Blocks.DEEPSLATE)) rock = true;
                    else throw new AssertionError("Unexpected ore host " + state);
                    if (gold && rock) return;
                }
            }
        }
        throw new AssertionError("Expected ore and surrounding deepslate in a generated chunk");
    }

    private static void surface(ServerLevel level, BlockPos bottom, net.minecraft.world.level.block.Block dial) {
        var placements = level.registryAccess().lookupOrThrow(Registries.PLACED_FEATURE);
        var biome = level.getBiome(bottom).value().getGenerationSettings();
        for (var name : new String[]{"pumpkins", "melons"}) {
            var feature = placements.getOptional(Identifier.parse("rustfabric_lifecycle:" + name)).orElseThrow();
            if (!biome.hasFeature(feature)) throw new AssertionError("Missing surface selection " + name);
        }
        var hay = placements.getOptional(Identifier.parse("rustfabric_lifecycle:hay")).orElseThrow();
        var plains = level.registryAccess().lookupOrThrow(Registries.BIOME).getOrThrow(Biomes.PLAINS).value();
        if (biome.hasFeature(hay) || !plains.getGenerationSettings().hasFeature(hay)) {
            throw new AssertionError("Surface decorator leaked across biomes");
        }
        if (placements.containsKey(Identifier.parse("rustfabric_lifecycle:dead_scatter"))) {
            throw new AssertionError("Unreachable scatter was retained");
        }
        var chunk = level.getChunkAt(bottom);
        var test = new BlockPos.MutableBlockPos();
        int pumpkins = 0;
        for (int x = 0; x < 16; x++) {
            for (int z = 0; z < 16; z++) {
                test.set(bottom.getX() + x, bottom.getY() + 15, bottom.getZ() + z);
                if (!chunk.getBlockState(test).is(dial)) throw new AssertionError("Supporting block replaced");
                var state = chunk.getBlockState(test.move(0, 1, 0));
                if (state.is(Blocks.PUMPKIN)) pumpkins++;
                else if (!state.isAir()) throw new AssertionError("Unexpected surface decoration " + state);
                if (!chunk.getBlockState(test.move(0, 1, 0)).isAir()) {
                    throw new AssertionError("Second placement stacked over an invalid supporting block");
                }
            }
        }
        if (pumpkins == 0 || pumpkins > 16) throw new AssertionError("Scatter count " + pumpkins);
    }

    static void climate(Level level) {
        var biomes = level.registryAccess().lookupOrThrow(Registries.BIOME);
        var selected = biomes.getOrThrow(Biomes.THE_VOID).value();
        var other = biomes.getOrThrow(Biomes.PLAINS).value();
        var quarry = selected.getSpecialEffects();
        var plains = other.getSpecialEffects();
        if ((quarry.foliageColorOverride().orElseThrow() & 0xffffff) != 0x2863be
                || (plains.grassColorOverride().orElseThrow() & 0xffffff) != 0x44ab38
                || quarry.grassColorOverride().isPresent() || plains.foliageColorOverride().isPresent()) {
            throw new AssertionError("Biome feature and structure selector mismatch");
        }
        if (!selected.hasPrecipitation() || selected.getBaseTemperature() != 1.375F
                || (selected.getWaterColor() & 0xffffff) != 0x256891) {
            throw new AssertionError("Biome update absent after load or synchronization");
        }
        if (other.getBaseTemperature() == 1.375F || (other.getWaterColor() & 0xffffff) == 0x256891) {
            throw new AssertionError("Biome modification crossed its selector");
        }
    }

    private static BlockPos marker(ServerLevel level) {
        return new BlockPos(80, level.getMinY() + 18, 80);
    }

    static void store(MinecraftServer server) {
        var level = checked(server);
        var at = marker(level);
        var actor = server.getPlayerList().getPlayers().getFirst();
        var original = actor.level();
        if (original == level) throw new AssertionError("Player unexpectedly already in quarry");
        var prior = original.getBlockState(at);
        if (!level.isEmptyBlock(at) || !level.setBlockAndUpdate(at, Blocks.AMETHYST_BLOCK.defaultBlockState())
                || actor.level() != original || original.getBlockState(at) != prior) {
            throw new AssertionError("Quarry change crossed level boundaries or surface was occupied");
        }
    }

    static void reopen(MinecraftServer server) {
        var level = checked(server);
        var at = marker(level);
        var actor = server.getPlayerList().getPlayers().getFirst();
        var original = actor.level();
        var prior = original.getBlockState(at);
        if (original == level || !level.getBlockState(at).is(Blocks.AMETHYST_BLOCK)
                || !level.setBlockAndUpdate(at, Blocks.AIR.defaultBlockState())
                || !level.isEmptyBlock(at) || actor.level() != original || original.getBlockState(at) != prior) {
            throw new AssertionError("Quarry identity, persisted state or isolated removal changed");
        }
    }
}
