package dev.rustfabric.tests;

import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.Holder;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.tags.GameEventTags;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.SculkSensorBlock;
import net.minecraft.world.level.block.entity.SculkSensorBlockEntity;
import net.minecraft.world.level.block.state.properties.SculkSensorPhase;
import net.minecraft.world.level.gameevent.GameEvent;
import net.minecraft.world.level.gameevent.vibrations.VibrationSystem;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

public final class VibrationTest {
    private static Identifier id(String name) {
        return Identifier.parse("rustfabric_lifecycle:" + name);
    }

    private static Holder<GameEvent> event(String name) {
        return BuiltInRegistries.GAME_EVENT.getOrThrow(ResourceKey.create(Registries.GAME_EVENT, id(name)));
    }

    @GameTest(maxTicks = 80)
    public void vibrationFrequency(GameTestHelper test) {
        var level = test.getLevel();
        var ring = event("ring");
        var unheard = event("unheard");
        test.assertTrue(GameEvent.STEP.is(GameEventTags.VIBRATIONS)
                && VibrationSystem.getGameEventFrequency(GameEvent.STEP) == 1, "Vanilla step retained");
        test.assertTrue(ring.is(GameEventTags.VIBRATIONS) && ring.value().notificationRadius() == 16
                && VibrationSystem.getGameEventFrequency(ring) == 9, "Tagged custom event");
        test.assertTrue(!unheard.is(GameEventTags.VIBRATIONS)
                && VibrationSystem.getGameEventFrequency(unheard) == 5, "Untagged control has a frequency");
        test.assertTrue(VibrationSystem.getGameEventFrequency(event("silent")) == VibrationSystem.NO_VIBRATION_FREQUENCY,
            "No frequency by default");

        // Isolate the sensor from other fixtures. The chime and sensor share
        // a face, so their one-block signal path is unobstructed.
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var wool = BuiltInRegistries.BLOCK.getOptional(Identifier.parse("minecraft:white_wool")).orElseThrow();
        var source = new BlockPos(1, 0, 1);
        var sensor = source.above();
        for (int x = 0; x < 3; x++) for (int y = 0; y < 3; y++) for (int z = 0; z < 3; z++) {
            test.setBlock(new BlockPos(x, y, z), wool);
        }
        test.setBlock(source, BuiltInRegistries.BLOCK.getOptional(id("chime")).orElseThrow());
        test.setBlock(sensor, Blocks.SCULK_SENSOR);
        var origin = test.absolutePos(source);
        test.runAtTickTime(2, () -> level.gameEvent(unheard, origin, new GameEvent.Context(null, null)));
        test.runAtTickTime(8, () -> {
            test.assertTrue(SculkSensorBlock.getPhase(test.getBlockState(sensor)) == SculkSensorPhase.INACTIVE,
                "An untagged event cannot activate a sculk sensor");
            var hit = new BlockHitResult(Vec3.atCenterOf(origin), Direction.UP, origin, false);
            test.assertTrue(test.getBlockState(source).useWithoutItem(level, player, hit) == InteractionResult.SUCCESS_SERVER,
                "Rust event broadcast accepted on the owner thread");
        });
        test.runAtTickTime(14, () -> {
            var tile = (SculkSensorBlockEntity) level.getBlockEntity(test.absolutePos(sensor));
            test.assertTrue(SculkSensorBlock.getPhase(test.getBlockState(sensor)) == SculkSensorPhase.ACTIVE
                && tile != null && tile.getLastVibrationFrequency() == 9, "Rust notification reached a real sculk sensor");
            test.succeed();
        });
    }
}
