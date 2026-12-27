// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import com.sk89q.worldedit.world.snapshot.experimental.fs.FileSystemSnapshotDatabase;
import java.net.URI;
import java.time.ZoneId;
import java.time.ZonedDateTime;
import java.util.function.Consumer;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.level.block.Blocks;

/** Exercise the server-configured, disposable two-backup profile only. */
final class SnapshotChoiceLive {
    private SnapshotChoiceLive() {}

    static void run(GameTestHelper test, Player actor, ServerPlayer player) {
        var sessions = WorldEdit.getInstance().getSessionManager();
        var session = sessions.get(actor);
        var level = player.level();
        var at = new BlockPos(3, 160, 3);
        var previous = level.getBlockState(at);
        var source = player.createCommandSourceStack();
        Consumer<String> run = text -> level.getServer().getCommands().performPrefixedCommand(source, text);
        String directory = "2025-03-01-08-15-30";
        var date = ZonedDateTime.of(2025, 3, 1, 8, 15, 30, 0, ZoneId.systemDefault());
        try {
            level.setBlockAndUpdate(at, Blocks.GLASS.defaultBlockState());
            run.accept("//sel cuboid");
            run.accept("//pos1 3,160,3");
            run.accept("//pos2 3,160,3");
            run.accept("/snap use " + directory);
            var fromCommand = session.getSnapshotExperimental();
            test.assertTrue(SnapshotInfo.create(FileSystemSnapshotDatabase.createUri(directory), date).equals(fromCommand)
                    && session.getSnapshotExperimental() == fromCommand, "Command lost the backup name, date or identity");
            run.accept("//restore");
            test.assertTrue(level.getBlockState(at).is(Blocks.EMERALD_BLOCK), "Wrong command snapshot");
            var plugin = SnapshotInfo.create(FileSystemSnapshotDatabase.createUri("api%2Farchive"), date);
            session.setSnapshotExperimental(plugin);
            run.accept("//restore");
            test.assertTrue(level.getBlockState(at).is(Blocks.GOLD_BLOCK)
                    && session.getSnapshotExperimental() == plugin, "API snapshot was replaced or decoded twice");
            run.accept("//restore " + directory);
            test.assertTrue(level.getBlockState(at).is(Blocks.EMERALD_BLOCK)
                    && session.getSnapshotExperimental() == plugin, "One-off restore changed the selection");
            run.accept("//undo");
            test.assertTrue(level.getBlockState(at).is(Blocks.GOLD_BLOCK), "Snapshot edit did not enter history");
            session.setSnapshotExperimental(SnapshotInfo.create(URI.create("other:" + directory), date));
            run.accept("//restore");
            test.assertTrue(level.getBlockState(at).is(Blocks.GOLD_BLOCK), "Restored a foreign snapshot provider");
            run.accept("/snapshot use " + directory);
            test.assertTrue(fromCommand.equals(session.getSnapshotExperimental()), "Command failed to replace API choice");
        } finally {
            sessions.remove(actor);
            level.setBlockAndUpdate(at, previous);
        }
        System.out.println("RF_SNAPSHOT_CHOICE API, commands, escaped archive, explicit override and undo OK");
    }
}
