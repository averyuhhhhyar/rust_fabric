package dev.rustfabric.tests;

import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.fabric.api.lookup.v1.block.BlockApiLookup;
import net.fabricmc.fabric.api.lookup.v1.entity.EntityApiLookup;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.Blocks;

/** A separate Java mod supplies primary providers after the Rust mod's first successful fallback. */
final class LookupChecks {
    static void verify(GameTestHelper test) throws Exception {
        var key = Identifier.parse("rustfabric_lifecycle:backup");
        var blocks = BlockApiLookup.get(key, Integer.class, Direction.class);
        var entities = EntityApiLookup.get(key, Integer.class, Direction.class);
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var level = test.getLevel();
        var relative = new BlockPos(1, 0, 1);
        var at = test.absolutePos(relative);
        test.setBlock(relative, Blocks.STONE);
        test.assertTrue(blocks.getProvider(Blocks.STONE) == null && entities.getProvider(player.getType()) == null,
            "Fallbacks leave the primary slots free");
        test.assertTrue(blocks.find(level, at, Direction.UP) == at.getY() && blocks.find(level, at, null) == null
            && entities.find(player, Direction.NORTH) == player.getId() && entities.find(player, null) == null,
            "The Rust fallbacks answer only the declared sides");
        var state = level.getBlockState(at);
        var task = new FutureTask<>(() -> blocks.find(level, at, state, null, Direction.UP));
        Thread.startVirtualThread(task);
        test.assertTrue(task.get(2, TimeUnit.SECONDS) == null, "Workers cannot enter a live fallback");
        test.setBlock(relative, Blocks.DIRT);
        test.assertTrue(blocks.find(level, at, null) == Integer.MIN_VALUE && blocks.find(level, at, Direction.UP) == null,
            "Replacing the block selects another Rust handler");
        test.setBlock(relative, Blocks.COBBLESTONE);
        test.assertTrue(blocks.find(level, at, null) == null && blocks.find(level, at, Direction.UP) == null,
            "No result from an unrelated block");
        test.setBlock(relative, Blocks.STONE);

        var primary = new AtomicInteger(41);
        blocks.registerForBlocks((world, pos, current, data, side) -> primary.get() == 0 ? null : primary.get(),
            Blocks.STONE);
        entities.registerForTypes((target, side) -> primary.get() == 0 ? null : primary.get(), player.getType());
        var later = new AtomicInteger();
        blocks.registerFallback((world, pos, current, data, side) -> later.incrementAndGet());
        entities.registerFallback((target, side) -> later.incrementAndGet());
        test.assertTrue(blocks.find(level, at, Direction.UP) == 41 && entities.find(player, Direction.NORTH) == 41,
            "Both later primary providers take precedence");
        primary.set(0);
        test.assertTrue(blocks.find(level, at, Direction.UP) == at.getY()
            && entities.find(player, Direction.NORTH) == player.getId() && later.get() == 0,
            "A declining primary reaches Rust and stops at its first answer");
        test.assertTrue(blocks.find(level, at, null) == 1 && entities.find(player, null) == 2 && later.get() == 2,
            "A Rust miss continues to the later fallback exactly once");
    }
}
