// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.history.change.Change;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.item.ItemTypes;
import java.util.ArrayList;
import java.util.function.Consumer;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/** Run with the logged-in RFActor. Exercise the actual Fabric and Brigadier entrypoints. */
final class BrushHistoryLive {
    private BrushHistoryLive() {}

    private static void failedReplay(GameTestHelper test, LocalSession session, Player actor) {
        var expected = new IllegalArgumentException("custom change");
        var change = new Change() {
            int calls;
            private void attempt() {
                try {
                    session.clearHistory();
                    throw new AssertionError("Reentrant mutation moved the live cursor");
                } catch (IllegalStateException guarded) {
                    // A nested dispatch must not wait on its own active history frame.
                    if (++calls < 4) throw expected;
                }
            }
            @Override public void undo(UndoContext context) { attempt(); }
            @Override public void redo(UndoContext context) { attempt(); }
        };
        try (var edit = session.createEditSession(actor)) {
            edit.getChangeSet().add(change);
            session.remember(edit);
            for (int i = 0; i < 3; i++) {
                try {
                    if (i == 0) session.undo(null, actor);
                    else session.redo(null, actor);
                    throw new AssertionError("Replay swallowed the custom change failure");
                } catch (IllegalArgumentException failure) {
                    test.assertTrue(failure == expected, "Lost the original exception");
                }
                test.assertTrue(session.undo(null, actor) == null, "Failed undo did not claim exactly one slot");
            }
            test.assertTrue(session.redo(null, actor) == edit && change.calls == 4, "Failed redo was not retryable");
        }
        session.clearHistory();
    }

    static void run(GameTestHelper test, Player actor, ServerPlayer player) throws Exception {
        var sessions = WorldEdit.getInstance().getSessionManager();
        var session = sessions.get(actor);
        var level = test.getLevel();
        var commands = level.getServer().getCommands();
        var source = player.createCommandSourceStack();
        var console = level.getServer().createCommandSourceStack(level);
        Consumer<String> run = text -> commands.performPrefixedCommand(source, text);
        var at = test.absolutePos(new BlockPos(2, 2, 2));
        var point = FabricAdapter.get().adapt(at);
        var coordinates = at.getX() + "," + at.getY() + "," + at.getZ();
        var previous = level.getBlockState(at);
        var hand = player.getMainHandItem();
        var edits = new ArrayList<EditSession>();
        try {
            session.clearHistory();
            level.setBlockAndUpdate(at, Blocks.STONE.defaultBlockState());
            player.setItemInHand(InteractionHand.MAIN_HAND, new ItemStack(Items.STICK));
            var brush = session.forceBrush(ItemTypes.STICK, (edit, target, fill, radius) -> {
                edits.add(edit);
                edit.setBlock(point, BlockTypes.COBBLESTONE.getDefaultState());
            }, "worldedit.brush.sphere");
            brush.setRange(3);
            brush.setTraceMask(position -> true);
            var hit = new BlockHitResult(Vec3.atCenterOf(at), Direction.UP, at, false);
            var result = UseBlockCallback.EVENT.invoker().interact(player, level, InteractionHand.MAIN_HAND, hit);
            test.assertTrue(result == InteractionResult.SUCCESS && edits.size() == 1
                    && level.getBlockState(at).is(Blocks.COBBLESTONE), "Expected one public brush write");
            var original = edits.getFirst();

            run.accept("//sel cuboid");
            run.accept("//pos1 " + coordinates);
            run.accept("//pos2 " + coordinates);
            run.accept("//set glass");
            test.assertTrue(level.getBlockState(at).is(Blocks.GLASS), "Native edit did not follow the brush");
            run.accept("//undo");
            test.assertTrue(level.getBlockState(at).is(Blocks.COBBLESTONE), "Undo skipped the native edit");
            commands.performPrefixedCommand(console.withPermission(PermissionSet.NO_PERMISSIONS), "//undo 1 RFActor");
            test.assertTrue(level.getBlockState(at).is(Blocks.COBBLESTONE), "Unauthorized edit replay");
            commands.performPrefixedCommand(console, "//undo 1 RFActor");
            test.assertTrue(level.getBlockState(at).is(Blocks.STONE), "Console did not undo the public brush");
            test.assertTrue(session.redo(null, actor) == original && level.getBlockState(at).is(Blocks.COBBLESTONE),
                    "Redo did not return the original brush session");
            run.accept("//redo");
            test.assertTrue(level.getBlockState(at).is(Blocks.GLASS), "Command cursor did not follow API redo");
            run.accept("//undo 2");
            test.assertTrue(level.getBlockState(at).is(Blocks.STONE), "Mixed batch did not reach the first edit");
            run.accept("//set dirt");
            test.assertTrue(session.redo(null, actor) == null, "Abandoned public redo survived a native branch");
            var projected = session.undo(null, actor);
            test.assertTrue(projected != null && projected.size() == 1 && level.getBlockState(at).is(Blocks.STONE),
                    "Direct undo did not expose the native edit");
            test.assertTrue(session.redo(null, actor) == projected && level.getBlockState(at).is(Blocks.DIRT),
                    "Direct redo replaced the materialized edit");
            run.accept("//undo");
            test.assertTrue(level.getBlockState(at).is(Blocks.STONE), "Projected edit lost on the command path");
            run.accept("//redo");
            session.clearHistory();
            run.accept("//undo");
            test.assertTrue(level.getBlockState(at).is(Blocks.DIRT), "Direct clear left stale command edits");

            session.remember(original);
            session.remember(original);
            test.assertTrue(session.undo(null, actor) == original && session.undo(null, actor) == original
                    && session.undo(null, actor) == null, "Repeated edit identity collapsed occurrences");
            run.accept("//clearhistory");
            test.assertTrue(session.redo(null, actor) == null, "Command clear left a public redo");
            failedReplay(test, session, actor);
            session.remember(original);
            sessions.remove(actor);
            level.setBlockAndUpdate(at, Blocks.GLASS.defaultBlockState());
            run.accept("//undo");
            test.assertTrue(level.getBlockState(at).is(Blocks.GLASS), "Replayed an edit from a retired session");
            test.assertTrue(sessions.get(actor).undo(null, actor) == null, "A replacement inherited detached edits");
        } finally {
            player.setItemInHand(InteractionHand.MAIN_HAND, hand);
            level.setBlockAndUpdate(at, previous);
        }
        System.out.println("RF_HISTORY brush and native undo, console ownership, API identity, branch and retirement OK");
    }
}
