// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.world.level.block.Blocks;

/** The caller owns a single-block dirt selection and an empty history. */
final class MaskLive {
    private MaskLive() {}

    static boolean rejected(Mask mask, BlockVector3 point) {
        try {
            mask.test(point);
            return false;
        } catch (IllegalStateException unavailable) {
            return true;
        }
    }

    static Mask run(GameTestHelper test, Player actor, LocalSession session,
                    Consumer<String> run, BlockPos at) throws Exception {
        var level = test.getLevel();
        var point = FabricAdapter.get().adapt(at);
        test.assertTrue(level.getBlockState(at).is(Blocks.DIRT), "Missing dirt at the selection");
        Mask deny = Masks.negate(Masks.alwaysTrue());
        session.setMask(deny);
        run.accept("//set glass");
        test.assertTrue(level.getBlockState(at).is(Blocks.DIRT) && session.getMask() == deny, "Ignored constant mask");

        run.accept("//gmask dirt");
        Mask command = session.getMask();
        test.assertTrue(command != null && command.test(point), "Missing command mask");
        try (var edit = session.createEditSession(actor)) {
            test.assertTrue(edit.getMask() == command, "Lost the mask on edit construction");
        }
        var wrongThread = new FutureTask<>(() -> rejected(command, point));
        Thread.startVirtualThread(wrongThread);
        test.assertTrue(wrongThread.get(2, TimeUnit.SECONDS), "Command mask used by another thread");
        run.accept("/gmask stone");
        var stone = session.getMask();
        test.assertTrue(stone != null && !stone.test(point) && rejected(command, point),
                "Retained mask tested its replacement");
        run.accept("//gmask");
        test.assertTrue(session.getMask() == null && rejected(stone, point), "Command clear left an active mask");

        var tested = new ArrayList<BlockVector3>();
        var owner = Thread.currentThread();
        Mask alternating = p -> {
            test.assertTrue(owner == Thread.currentThread(), "Mask left the game thread");
            tested.add(p);
            var current = session.getMask();
            try {
                session.setMask(null);
                throw new AssertionError("Reentrant mask assignment");
            } catch (IllegalStateException busy) {
                test.assertTrue(session.getMask() == current, "Failed assignment detached the mask");
            }
            return tested.size() % 2 == 0;
        };
        session.setMask(alternating);
        session.setBlockChangeLimit(0);
        run.accept("//set glass");
        test.assertTrue(tested.isEmpty(), "Mask invoked before admission");
        session.setBlockChangeLimit(7);
        run.accept("//set glass");
        test.assertTrue(tested.equals(List.of(point)) && level.getBlockState(at).is(Blocks.DIRT),
                "Rejected point mutated or evaluated twice");
        run.accept("//set glass");
        test.assertTrue(session.getMask() == alternating && tested.equals(List.of(point, point))
                && level.getBlockState(at).is(Blocks.GLASS), "Plugin result was cached or reordered");
        session.setMask(null);
        run.accept("//undo");
        test.assertTrue(level.getBlockState(at).is(Blocks.DIRT), "Accepted write missing from history");
        session.clearHistory();
        run.accept("//gmask dirt");
        return session.getMask();
    }
}
