package dev.rustfabric.tests;

import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.util.ProblemReporter;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntitySpawnRequest;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.ai.attributes.Attributes;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.storage.TagValueOutput;

public final class MobBehaviorTest {
    private static Identifier id(String path) {
        return Identifier.parse("rustfabric_lifecycle:" + path);
    }

    @GameTest(maxTicks = MobReload.MAX_TICKS)
    public void chunkReload(GameTestHelper test) {
        new MobReload(test).start();
    }

    @GameTest(maxTicks = 60)
    public void attributesAndGoals(GameTestHelper test) {
        var sentinel = BuiltInRegistries.ENTITY_TYPE.getOptional(id("sentinel")).orElseThrow();
        var glider = BuiltInRegistries.ENTITY_TYPE.getOptional(id("glider")).orElseThrow();
        var alertness = BuiltInRegistries.ATTRIBUTE.getOrThrow(ResourceKey.create(Registries.ATTRIBUTE, id("alertness")));
        var left = new BlockPos(0, 1, 1);
        var right = new BlockPos(2, 1, 1);
        for (int x = 0; x < 3; x++) test.setBlock(new BlockPos(x, 0, 1), Blocks.STONE);
        Mob actor = (Mob)test.spawn(sentinel, left);
        Mob other = (Mob)test.spawn(glider, right);
        other.setNoAi(true);
        test.assertTrue(actor.getHealth() == 38 && actor.getMaxHealth() == 38
            && actor.getAttribute(Attributes.MAX_HEALTH).getBaseValue() == 32, "Intrinsic bonus and base");
        test.assertTrue(actor.getAttributeValue(alertness) == 7
            && other.getAttribute(alertness) == null, "Custom ranged attribute scoped to sentinel");
        actor.getAttribute(alertness).setBaseValue(17);
        test.assertTrue(actor.getAttributeValue(alertness) == 10, "Clamp custom attribute");
        actor.getAttribute(alertness).setBaseValue(3);
        actor.setHealth(25);
        test.runAfterDelay(32, () -> {
            test.assertTrue(actor.getTarget() == other, "Nearest matching living target");
            var output = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, test.getLevel().registryAccess());
            test.assertTrue(actor.save(output), "Save the sentinel");
            var tag = output.buildResult();
            test.assertTrue(tag.getInt("RustFabricData").orElseThrow() == 6, "Ordered start, tick and stop with competing LOOK goals");
            Mob loaded = (Mob)EntityType.loadEntityRecursive(tag, test.getLevel(),
                new EntitySpawnRequest(EntitySpawnReason.LOAD, false), e -> e);
            test.assertTrue(loaded != null && loaded.getMaxHealth() == 38
                && loaded.getHealth() == 25 && loaded.getAttributeValue(alertness) == 3,
                "Reload preserves overrides without duplicating the intrinsic modifier");
            other.discard();
            actor.discard();
            test.succeed();
        });
    }
}
