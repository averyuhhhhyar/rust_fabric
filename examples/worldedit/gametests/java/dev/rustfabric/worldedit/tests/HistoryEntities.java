// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.history.UndoContext;
import java.util.ArrayList;
import java.util.UUID;
import net.minecraft.commands.CommandSourceStack;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.decoration.ArmorStand;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;

/** One occurrence, first claimed through the API, replayed by a moderator while offline. */
final class HistoryEntities implements AutoCloseable {
    private final GameTestHelper test;
    private final BlockPos base;
    private final BlockState before;
    private final BlockState top;
    private final String tag = "rf_history_" + UUID.randomUUID();
    private UUID previous;
    private EditSession edit;

    HistoryEntities(GameTestHelper test, BlockPos base) {
        this.test = test;
        this.base = base;
        before = test.getLevel().getBlockState(base);
        top = test.getLevel().getBlockState(base.above());
    }

    void cut(CommandSourceStack admin, ServerPlayer player, Player actor, LocalSession session) throws Exception {
        var level = test.getLevel();
        level.setBlockAndUpdate(base, Blocks.GLASS.defaultBlockState());
        level.setBlockAndUpdate(base.above(), Blocks.AIR.defaultBlockState());
        var stand = new ArmorStand(level, base.getX() + 0.5, base.getY() + 1, base.getZ() + 0.5);
        stand.addTag(tag);
        stand.setNoGravity(true);
        previous = stand.getUUID();
        test.assertTrue(level.addFreshEntity(stand), "History stand missing");
        var commands = level.getServer().getCommands();
        var source = admin.withEntity(player);
        commands.performPrefixedCommand(source, "//sel cuboid");
        commands.performPrefixedCommand(source, "//pos1 " + coords(base));
        commands.performPrefixedCommand(source, "//pos2 " + coords(base.above()));
        commands.performPrefixedCommand(source, "//cut -e");
        removed();
        edit = session.undo(null, actor);
        test.assertTrue(edit != null, "Missing API edit for command cut");
        restored();
        // An arbitrary plugin cannot use an iterator to replay stale entity handles.
        var marker = edit.getChangeSet().forwardIterator().next();
        try {
            marker.redo(new UndoContext());
            throw new AssertionError("Direct replay of a native entity history marker");
        } catch (IllegalStateException expected) {
            test.assertTrue(stands().size() == 1, "Detached change touched entity");
        }
        test.assertTrue(session.redo(null, actor) == edit, "Original mixed edit lost");
        removed();
    }

    void afterReconnect(Player actor, LocalSession session, EditSession last) {
        test.assertTrue(session.undo(null, actor) == last, "Incorrect edit before mixed undo");
        test.assertTrue(session.undo(null, actor) == edit, "Mixed edit identity lost on reconnect");
        restored();
        test.assertTrue(session.redo(null, actor) == edit, "Mixed redo replaced edit");
        removed();
        test.assertTrue(session.redo(null, actor) == last, "Incorrect edit after mixed redo");
        System.out.println("RF_HISTORY_ENTITIES mixed cut, API, cached command and reconnect OK");
    }

    void removed() {
        test.assertTrue(test.getLevel().getBlockState(base).isAir() && stands().isEmpty(),
                "Mixed history failed to remove the original entity and block");
    }

    void restored() {
        var values = stands();
        test.assertTrue(test.getLevel().getBlockState(base).is(Blocks.GLASS) && values.size() == 1,
                "Mixed history failed to restore one entity and the block");
        var stand = values.getFirst();
        test.assertTrue(!stand.getUUID().equals(previous) && stand.isNoGravity()
                && stand.blockPosition().equals(base.above()), "Wrong identity or stand state");
        previous = stand.getUUID();
    }

    private ArrayList<ArmorStand> stands() {
        var found = new ArrayList<ArmorStand>();
        for (var value : test.getLevel().getAllEntities()) {
            if (value instanceof ArmorStand stand && !stand.isRemoved() && stand.entityTags().contains(tag)) {
                found.add(stand);
            }
        }
        return found;
    }

    private static String coords(BlockPos p) {
        return p.getX() + "," + p.getY() + "," + p.getZ();
    }

    @Override public void close() {
        for (var stand : stands()) stand.discard();
        test.getLevel().setBlockAndUpdate(base, before);
        test.getLevel().setBlockAndUpdate(base.above(), top);
    }
}
