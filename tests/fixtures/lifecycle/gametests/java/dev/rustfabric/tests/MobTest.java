package dev.rustfabric.tests;

import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.world.attribute.EnvironmentAttributes;
import net.minecraft.world.entity.SpawnPlacements;
import net.minecraft.world.entity.SpawnPlacementTypes;
import net.minecraft.world.level.biome.Biomes;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.resources.Identifier;
import net.minecraft.util.ProblemReporter;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntitySpawnRequest;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.item.SpawnEggItem;
import net.minecraft.world.item.context.UseOnContext;
import net.minecraft.world.level.storage.TagValueOutput;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

public final class MobTest {
    private static final String ID = "rustfabric_lifecycle:glider";

    private static CompoundTag save(GameTestHelper test, Entity entity) {
        var output = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, test.getLevel().registryAccess());
        test.assertTrue(entity.save(output), "Save mob");
        return output.buildResult();
    }

    // GameTestServer chooses a random horizontal origin. Test an even
    // and odd absolute X within the same three-block structure.
    private static void placement(GameTestHelper test, EntityType<?> type) {
        var level = test.getLevel();
        var left = new BlockPos(0, 1, 1);
        boolean first = test.absolutePos(left).getX() % 2 == 0;
        var even = first ? left : left.east();
        var odd = first ? left.east() : left;
        var site = test.absolutePos(even);
        var neighbor = test.absolutePos(odd);
        test.setBlock(even.below(), Blocks.STONE);
        test.assertTrue(!SpawnPlacements.checkSpawnRules(type, level, EntitySpawnReason.NATURAL, site, level.getRandom()),
            "Valid solid ground outside the dirt tag");
        test.setBlock(even.below(), Blocks.DIRT);
        test.setBlock(odd.below(), Blocks.DIRT);
        test.assertTrue(SpawnPlacements.isSpawnPositionOk(type, level, site)
            && SpawnPlacements.checkSpawnRules(type, level, EntitySpawnReason.NATURAL, site, level.getRandom()),
            "Ground, height and Rust predicate permit this spawn");
        test.assertTrue(!SpawnPlacements.checkSpawnRules(type, level, EntitySpawnReason.NATURAL, neighbor, level.getRandom())
            && !SpawnPlacements.checkSpawnRules(type, level, EntitySpawnReason.CHUNK_GENERATION, site, level.getRandom()),
            "Rust predicate rejects the other column and generation phase");
        test.assertTrue(SpawnPlacements.checkSpawnRules(type, level, EntitySpawnReason.SPAWNER, neighbor, level.getRandom()),
            "Natural spawn predicate does not change spawner behavior");
        test.setBlock(even.below(), Blocks.AIR);
        test.setBlock(odd.below(), Blocks.AIR);
    }

    @GameTest
    public void declaredMob(GameTestHelper test) {
        var type = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse(ID)).orElseThrow();
        test.assertTrue(type.getCategory() == MobCategory.CREATURE && type.canSerialize()
            && type.canSummon(), "Mob category and capabilities");
        test.assertTrue(type.clientTrackingRange() == 8 && type.updateInterval() == 4, "Tracking settings");
        var pos = new BlockPos(1, 1, 1);
        var level = test.getLevel();
        test.assertTrue(SpawnPlacements.getPlacementType(type) == SpawnPlacementTypes.ON_GROUND
            && SpawnPlacements.getHeightmapType(type) == Heightmap.Types.MOTION_BLOCKING_NO_LEAVES,
            "Natural ground placement");
        var biomes = level.registryAccess().lookupOrThrow(Registries.BIOME);
        var natural = EnvironmentAttributes.NATURAL_MOB_SPAWNS;
        var plains = biomes.getOrThrow(Biomes.PLAINS).value().getAttributes()
            .applyModifier(natural, natural.defaultValue()).getMobsInCategory(MobCategory.CREATURE).unwrap();
        var spawns = plains.stream().filter(entry -> entry.value().type() == type).toList();
        test.assertTrue(spawns.size() == 1 && spawns.getFirst().weight() == 7
            && spawns.getFirst().value().count().minInclusive() == 1
            && spawns.getFirst().value().count().maxInclusive() == 3, "Natural spawn weight and bounds");
        var desert = biomes.getOrThrow(Biomes.DESERT).value().getAttributes()
            .applyModifier(natural, natural.defaultValue()).getMobsInCategory(MobCategory.CREATURE).unwrap();
        test.assertTrue(desert.stream().noneMatch(entry -> entry.value().type() == type), "Selector isolation");
        placement(test, type);
        var entity = test.spawn(type, pos);
        test.assertTrue(entity instanceof Mob mob && mob.isPersistenceRequired()
            && mob.getBbWidth() == 0.5f && mob.getBbHeight() == 0.875f, "Persistent mob dimensions");
        var saved = save(test, entity);
        test.assertTrue(saved.getInt("RustFabricData").orElseThrow() == ~entity.getId(), "Rust factory");
        saved.putInt("RustFabricData", Integer.MIN_VALUE);
        var loaded = EntityType.loadEntityRecursive(saved, level, new EntitySpawnRequest(EntitySpawnReason.LOAD, false), e -> e);
        test.assertTrue(loaded instanceof Mob mob && mob.getType() == type && mob.isPersistenceRequired()
            && loaded.getUUID().equals(entity.getUUID()), "Reload mob identity and persistence");
        test.assertTrue(save(test, loaded).getInt("RustFabricData").orElseThrow() == Integer.MIN_VALUE,
            "Stored data supersedes factory defaults");
        entity.discard();

        var center = test.absolutePos(pos);
        var server = level.getServer();
        var source = server.createCommandSourceStack(level).withPosition(Vec3.atCenterOf(center));
        server.getCommands().performPrefixedCommand(source, "summon " + ID);
        var summoned = test.getEntities(type);
        test.assertTrue(summoned.size() == 1, "Summon by registry ID");
        var first = summoned.getFirst();
        test.assertTrue(save(test, first).getInt("RustFabricData").orElseThrow() == ~first.getId(),
            "Summoned mob retains its own initial data");
        test.assertTrue(((Mob)first).isPersistenceRequired(), "Summon preserves persistence without a tag");
        var override = save(test, first);
        override.putBoolean(Mob.TAG_PERSISTENCE_REQUIRED, false);
        var transientMob = EntityType.loadEntityRecursive(override, level, new EntitySpawnRequest(EntitySpawnReason.LOAD, false), e -> e);
        test.assertTrue(transientMob instanceof Mob mob && !mob.isPersistenceRequired(), "Explicit false overrides the default");
        first.discard();

        var egg = BuiltInRegistries.ITEM.getOptional(Identifier.parse(ID + "_spawn_egg")).orElseThrow();
        var stack = egg.getDefaultInstance();
        test.assertTrue(egg instanceof SpawnEggItem && SpawnEggItem.spawnsEntity(stack, type), "Spawn egg type");
        var hit = new BlockHitResult(Vec3.atCenterOf(center), Direction.UP, center, false);
        test.assertTrue(egg.useOn(UseOnContext.nonPlayer(level, stack, hit)).consumesAction()
            && stack.isEmpty(), "Consume spawn egg");
        var spawned = test.getEntities(type);
        test.assertTrue(spawned.size() == 1 && spawned.getFirst() != first, "Spawn mob via egg");
        spawned.getFirst().discard();
        test.succeed();
    }
}
