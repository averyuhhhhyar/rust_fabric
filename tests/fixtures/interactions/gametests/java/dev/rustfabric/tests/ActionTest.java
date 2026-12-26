package dev.rustfabric.tests;

import dev.rustfabric.actions.Trace;
import net.fabricmc.fabric.api.event.player.AttackBlockCallback;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.level.GameType;
import net.minecraft.world.phys.BlockHitResult;

import static net.minecraft.world.InteractionHand.*;
import static net.minecraft.world.InteractionResult.*;

public final class ActionTest {
    private static void expect(InteractionResult actual, InteractionResult expected) {
        if (actual != expected) throw new AssertionError("Expected " + expected + ", got " + actual);
    }

    @GameTest
    public void decisions(GameTestHelper test) throws Exception {
        if (Trace.hits(67) == 1) {
            HeldGame.check(test);
            return;
        }
        var level = test.getLevel();
        var player = test.makeMockServerPlayer(GameType.SURVIVAL);
        var pos = test.absolutePos(BlockPos.ZERO);
        var hit = new BlockHitResult(player.position(), Direction.UP, pos, false);
        var attack = AttackBlockCallback.EVENT.invoker();
        expect(attack.interact(player, level, OFF_HAND, pos, Direction.UP), PASS);
        expect(attack.interact(player, level, MAIN_HAND, pos, Direction.UP), FAIL);
        var block = UseBlockCallback.EVENT.invoker();
        expect(block.interact(player, level, MAIN_HAND, hit), CONSUME);
        expect(block.interact(player, level, OFF_HAND, hit), CONSUME);
        var use = UseItemCallback.EVENT.invoker();
        expect(use.interact(player, level, OFF_HAND), SUCCESS_SERVER);
        expect(use.interact(player, level, MAIN_HAND), PASS);
        expect(use.interact(player, level, MAIN_HAND), FAIL);
        if (Trace.hits(0) != 2 || Trace.hits(1) != 2 || Trace.hits(2) != 1 || Trace.hits(3) != 1
                || Trace.hits(134) != 1 || Trace.hits(135) != 1 || Trace.hits(136) != 2) {
            throw new AssertionError("Wrong eligible listeners");
        }
        for (int slot = 4; slot < 134; ++slot) {
            if (Trace.hits(slot) != 0) throw new AssertionError("Client callback on server: " + slot);
        }
        test.succeed();
    }
}
