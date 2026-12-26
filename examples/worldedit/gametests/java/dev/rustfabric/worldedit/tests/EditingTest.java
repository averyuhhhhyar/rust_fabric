// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.tests;

import java.util.function.Consumer;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.phys.Vec3;

public final class EditingTest {
    @GameTest
    public void commandHistory(GameTestHelper test) {
        var level = test.getLevel();
        var server = level.getServer();
        var center = test.absolutePos(new BlockPos(2, 2, 2));
        var source = server.createCommandSourceStack(level).withPosition(Vec3.atCenterOf(center));
        Consumer<String> run = text -> server.getCommands().performPrefixedCommand(source, text);
        run.accept("//pos1");
        var other = center.offset(1, 1, 1);
        run.accept("//pos2 " + other.getX() + "," + other.getY() + "," + other.getZ());
        run.accept("//set stone");
        check(test, center, Blocks.STONE);
        check(test, other, Blocks.STONE);
        server.getCommands().performPrefixedCommand(source.withPermission(PermissionSet.NO_PERMISSIONS),
            "//set obsidian");
        check(test, center, Blocks.STONE);
        run.accept("//replace stone oak_log[axis=z]");
        check(test, center, Blocks.OAK_LOG);
        run.accept("//undo");
        check(test, other, Blocks.STONE);
        run.accept("/redo");
        check(test, other, Blocks.OAK_LOG);
        run.accept("//sphere gold_block 1");
        check(test, center, Blocks.GOLD_BLOCK);
        check(test, center.west(), Blocks.GOLD_BLOCK);
        check(test, other, Blocks.OAK_LOG);
        run.accept("//undo");
        check(test, center, Blocks.OAK_LOG);
        run.accept("//fill glass 1");
        check(test, center, Blocks.GLASS);
        check(test, center.east(), Blocks.OAK_LOG);
        System.out.println("worldedit:command-history-ok");
        test.succeed();
    }

    private static void check(GameTestHelper test, BlockPos at, Block expected) {
        var actual = test.getLevel().getBlockState(at).getBlock();
        if (actual != expected) {
            throw new AssertionError("Expected " + expected + " at " + at + ", got " + actual);
        }
    }
}
