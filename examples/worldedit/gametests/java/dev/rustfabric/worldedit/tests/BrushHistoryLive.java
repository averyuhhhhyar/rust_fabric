// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcConfiguration;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.history.change.Change;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.item.ItemTypes;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import com.sk89q.worldedit.world.snapshot.experimental.fs.FileSystemSnapshotDatabase;
import dev.rustfabric.worldedit.SessionZone;
import dev.rustfabric.worldedit.SnapshotTime;
import java.time.Instant;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Optional;
import java.util.Set;
import java.util.function.Consumer;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.permissions.LevelBasedPermissionSet;
import net.minecraft.server.permissions.PermissionSet;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.ai.village.poi.PoiTypeIds;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/** Run with the logged-in RFActor. Exercise the actual Fabric and Brigadier entrypoints. */
final class BrushHistoryLive {
    private BrushHistoryLive() {}

    private static boolean namedBarrel(GameTestHelper test, BlockPos at) {
        return test.getLevel().getBlockEntity(at) instanceof net.minecraft.world.level.block.entity.BarrelBlockEntity barrel
                && barrel.getCustomName() != null && barrel.getCustomName().getString().equals("Tin");
    }

    private static void barrelPoi(GameTestHelper test, BlockPos at, boolean present) {
        var manager = test.getLevel().getPoiManager();
        test.assertTrue(present ? manager.existsAtPosition(PoiTypeIds.FISHERMAN, at) : manager.getType(at).isEmpty(),
                "Incorrect barrel point of interest at " + at);
    }

    private static void richHistory(GameTestHelper test, LocalSession session, Player actor,
                                    Consumer<String> run, BlockPos at) {
        session.clearHistory();
        run.accept("//set minecraft:barrel{CustomName:\"Tin\"}");
        test.assertTrue(namedBarrel(test, at), "No named barrel before history test");
        barrelPoi(test, at, true);
        run.accept("//set stone");
        barrelPoi(test, at, false);
        var removal = session.undo(null, actor);
        test.assertTrue(removal != null && namedBarrel(test, at), "Undo lost previous block entity");
        barrelPoi(test, at, true);
        var insertion = session.undo(null, actor);
        test.assertTrue(insertion != null && test.getLevel().getBlockState(at).is(Blocks.DIRT),
                "Undo retained a removed barrel");
        barrelPoi(test, at, false);
        test.assertTrue(session.redo(null, actor) == insertion && namedBarrel(test, at),
                "Redo lost current block entity");
        barrelPoi(test, at, true);
        test.assertTrue(session.redo(null, actor) == removal && test.getLevel().getBlockState(at).is(Blocks.STONE),
                "Redo returned a different removal");
        barrelPoi(test, at, false);
        run.accept("//undo 2");
        test.assertTrue(test.getLevel().getBlockState(at).is(Blocks.DIRT), "Command could not replay materialized tags");
        barrelPoi(test, at, false);
        System.out.println("RF_HISTORY_POI barrel registration across command and API replay OK");

        var point = FabricAdapter.get().adapt(at);
        var world = actor.getWorld();
        var original = world.getBiome(point);
        var target = original.id().equals("minecraft:desert") ? "minecraft:plains" : "minecraft:desert";
        run.accept("//setbiome " + target);
        test.assertTrue(world.getBiome(point).id().equals(target), "Missing native biome edit");
        var climate = session.undo(null, actor);
        test.assertTrue(climate != null && world.getBiome(point).equals(original), "Undo lost previous biome");
        test.assertTrue(session.redo(null, actor) == climate && world.getBiome(point).id().equals(target),
                "Redo lost biome identity");
        run.accept("//undo");
        test.assertTrue(world.getBiome(point).equals(original), "Command could not replay materialized biome");
        session.clearHistory();
        System.out.println("RF_HISTORY_DATA native block entities and biomes shared across command and API replay OK");
    }


    private static Object[] column(GameTestHelper test, int x, int y, int z) {
        var chunk = test.getLevel().getChunk(x >> 4, z >> 4);
        var cells = new Object[16 * 257 * 16];
        int i = 0;
        for (int dy = 0; dy < 257; dy++) {
            for (int dz = 0; dz < 16; dz++) {
                for (int dx = 0; dx < 16; dx++) {
                    cells[i++] = chunk.getBiome(x + dx, y + dy, z + dz).value();
                }
            }
        }
        return cells;
    }

    private static void pagedHistory(GameTestHelper test, LocalSession session, Player actor,
                                     Consumer<String> run, BlockPos at, String coordinates) {
        // Use exactly one loaded chunk. The upper 256 entries need a second transfer.
        int x = at.getX() & -16;
        int z = at.getZ() & -16;
        int y = test.getLevel().getMinY();
        var before = column(test, x, y, z);
        var high = FabricAdapter.get().adapt(new BlockPos(x + 15, y + 256, z + 15));
        var world = actor.getWorld();
        var target = world.getBiome(high).id().equals("minecraft:desert") ? "minecraft:plains" : "minecraft:desert";
        session.clearHistory();
        try {
            run.accept("//pos1 " + x + "," + y + "," + z);
            run.accept("//pos2 " + (x + 15) + "," + (y + 256) + "," + (z + 15));
            run.accept("//setbiome " + target);
            var after = column(test, x, y, z);
            test.assertTrue(world.getBiome(high).id().equals(target)
                    && java.util.Arrays.stream(after).allMatch(cell -> cell == after[0]), "Incomplete column edit");
            var full = session.undo(null, actor);
            test.assertTrue(full != null && full.size() == before.length
                    && java.util.Arrays.equals(before, column(test, x, y, z)), "Missing page during biome undo");
            test.assertTrue(session.redo(null, actor) == full && java.util.Arrays.equals(after, column(test, x, y, z)),
                    "Paged redo changed content or identity");
            run.accept("//undo");
            test.assertTrue(java.util.Arrays.equals(before, column(test, x, y, z)), "Incomplete paged command undo");
        } finally {
            run.accept("//pos1 " + coordinates);
            run.accept("//pos2 " + coordinates);
            session.clearHistory();
        }
        System.out.println("RF_HISTORY_PAGES 65792 native rows, API identity and command undo OK");
    }



    private static Object[][] fourColumns(GameTestHelper test, int x, int y, int z) {
        return new Object[][] {
                column(test, x, y, z), column(test, x + 16, y, z),
                column(test, x, y, z + 16), column(test, x + 16, y, z + 16)
        };
    }

    // Only in the isolated, opt-in server profile. The fifth page starts
    // after exactly 262,144 biome writes and contains the top layer.
    private static void largeHistory(GameTestHelper test, LocalSession session, Player actor,
                                     Consumer<String> run, BlockPos at, String coordinates) {
        int x = at.getX() & -16;
        int z = at.getZ() & -16;
        int y = test.getLevel().getMinY();
        var before = fourColumns(test, x, y, z);
        var high = FabricAdapter.get().adapt(new BlockPos(x + 31, y + 256, z + 31));
        var world = actor.getWorld();
        var target = world.getBiome(high).id().equals("minecraft:desert") ? "minecraft:plains" : "minecraft:desert";
        session.clearHistory();
        try {
            run.accept("//pos1 " + x + "," + y + "," + z);
            run.accept("//pos2 " + (x + 31) + "," + (y + 256) + "," + (z + 31));
            run.accept("//setbiome " + target);
            var after = fourColumns(test, x, y, z);
            test.assertTrue(world.getBiome(high).id().equals(target)
                    && java.util.Arrays.stream(after).flatMap(java.util.Arrays::stream).allMatch(b -> b == after[0][0]),
                    "Incomplete four-column edit");
            var full = session.undo(null, actor);
            test.assertTrue(full != null && full.size() == 263_168
                    && java.util.Arrays.deepEquals(before, fourColumns(test, x, y, z)), "Missing fifth page on undo");
            test.assertTrue(session.redo(null, actor) == full
                    && java.util.Arrays.deepEquals(after, fourColumns(test, x, y, z)), "Missing fifth page on redo");
            run.accept("//undo");
            test.assertTrue(java.util.Arrays.deepEquals(before, fourColumns(test, x, y, z)), "Missing fifth page on command undo");
        } finally {
            if (!java.util.Arrays.deepEquals(before, fourColumns(test, x, y, z))) run.accept("//undo");
            run.accept("//pos1 " + coordinates);
            run.accept("//pos2 " + coordinates);
            session.clearHistory();
            test.assertTrue(java.util.Arrays.deepEquals(before, fourColumns(test, x, y, z)), "Large history left changed biomes");
        }
        System.out.println("RF_HISTORY_LARGE 263168 native rows, five pages and biome rollback OK");
    }


    private static void raisedHistory(GameTestHelper test, LocalSession session, Player actor,
                                      Consumer<String> run, BlockPos at) throws Exception {
        int previous = LocalSession.MAX_HISTORY_SIZE;
        try (var marker = session.createEditSession(actor)) {
            LocalSession.MAX_HISTORY_SIZE = 17;
            session.clearHistory();
            run.accept("//set stone");
            int[] visits = {0};
            marker.getChangeSet().add(new Change() {
                @Override public void undo(UndoContext context) { visits[0]--; }
                @Override public void redo(UndoContext context) { visits[0]++; }
            });
            for (int i = 0; i < 16; ++i) session.remember(marker);
            for (int i = 0; i < 16; ++i) {
                test.assertTrue(session.undo(null, actor) == marker, "Lost a repeated live occurrence");
            }
            // All sixteen JVM slots are retained by redo. Materializing the
            // older native edit requires a new slot beyond the first word.
            var projected = session.undo(null, actor);
            test.assertTrue(visits[0] == -16 && projected != null && projected != marker
                    && test.getLevel().getBlockState(at).is(Blocks.DIRT), "Slot 16 unavailable");
            test.assertTrue(session.redo(null, actor) == projected && session.redo(null, actor) == marker,
                    "Redo aliased a high slot");
            session.remember(marker);
            test.assertTrue(session.redo(null, actor) == null, "Branch retained abandoned redo");
            test.assertTrue(session.undo(null, actor) == marker && session.undo(null, actor) == marker
                    && session.undo(null, actor) == projected && session.undo(null, actor) == null
                    && test.getLevel().getBlockState(at).is(Blocks.DIRT), "Branch dropped slot 16");
        } finally {
            LocalSession.MAX_HISTORY_SIZE = previous;
            session.clearHistory();
        }
        System.out.println("RF_HISTORY_SIZE 17 entries, high slot materialization, identity and branch OK");
    }


    private static void retireDuringReplay(GameTestHelper test, Player actor, Consumer<String> run,
                                           String coordinates, BlockPos at) throws Exception {
        var sessions = WorldEdit.getInstance().getSessionManager();
        var current = sessions.get(actor);
        var level = test.getLevel();
        current.clearHistory();
        current.setMask(com.sk89q.worldedit.function.mask.Masks.alwaysTrue());
        run.accept("//sel cuboid");
        run.accept("//pos1 " + coordinates);
        run.accept("//pos2 " + coordinates);
        run.accept("//set stone");
        test.assertTrue(level.getBlockState(at).is(Blocks.STONE), "Missing native edit before retirement");
        try (var edit = current.createEditSession(actor)) {
            edit.getChangeSet().add(new Change() {
                private boolean used;
                @Override public void undo(UndoContext context) {
                    test.assertTrue(!used, "Replayed a retired undo");
                    used = true;
                    sessions.remove(actor);
                    test.assertTrue(sessions.get(actor) != current, "Reattached the active session");
                    sessions.remove(actor);
                }

                @Override public void redo(UndoContext context) {
                    throw new AssertionError("Replayed a retired redo");
                }
            });
            current.remember(edit);
            current.remember(edit);
            test.assertTrue(current.undo(null, actor) == edit, "Nested removal disrupted the active undo");
        }
        var fresh = sessions.get(actor);
        test.assertTrue(fresh != current && fresh.redo(null, actor) == null, "Detached redo survived");
        run.accept("//undo");
        test.assertTrue(level.getBlockState(at).is(Blocks.GLASS), "Detached undo hid a native edit");
        run.accept("//redo");
        test.assertTrue(level.getBlockState(at).is(Blocks.STONE), "Lost the surviving native redo");
        fresh.clearHistory();
        System.out.println("RF_RETIRE_HISTORY nested session removals preserve native edits OK");
    }

    @SuppressWarnings("deprecation")
    private static void failedReplay(GameTestHelper test, LocalSession session, Player actor) {
        var expected = new IllegalArgumentException("custom change");
        var change = new Change() {
            int calls;
            private void attempt() {
                test.assertTrue(session.getReorderMode() == EditSession.ReorderMode.FAST, "Nested order query failed");
                test.assertTrue(session.getSideEffectSet() == SideEffectSet.defaults(), "Nested effects query failed");
                try {
                    session.setFastMode(true);
                    throw new AssertionError("Reentrant change altered active side effects");
                } catch (IllegalStateException guarded) {
                    // The edit owns both settings until its callback returns.
                }
                try {
                    session.setReorderMode(EditSession.ReorderMode.NONE);
                    throw new AssertionError("Reentrant change altered an active queue");
                } catch (IllegalStateException guarded) {
                    // The current write policy must remain stable throughout this replay.
                }
                var snapshot = session.getSnapshotExperimental();
                try {
                    session.setSnapshotExperimental(null);
                    throw new AssertionError("Changed a snapshot in a live replay");
                } catch (IllegalStateException guarded) {
                    test.assertTrue(snapshot != null && session.getSnapshotExperimental() == snapshot,
                            "Reentrant snapshot selection leaked");
                }
                var zone = session.getTimeZone();
                try {
                    session.setTimezone(ZoneId.of("UTC"));
                    throw new AssertionError("Changed the time zone in a live replay");
                } catch (IllegalStateException guarded) {
                    test.assertTrue(session.getTimeZone() == zone, "Reentrant time zone leaked");
                }
                var placement = session.getPlacement();
                try {
                    session.togglePlacementPosition();
                    throw new AssertionError("Changed placement in a live replay");
                } catch (IllegalStateException guarded) {
                    test.assertTrue(session.getPlacement() == placement, "Reentrant placement leaked");
                }
                try {
                    session.setTimeout(Integer.MIN_VALUE);
                    throw new AssertionError("Changed the timeout in a live replay");
                } catch (IllegalStateException guarded) {
                    test.assertTrue(session.getTimeout() == 73, "Reentrant timeout leaked");
                }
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

    // Temporarily change only the test actor's privileges. The current JVM
    // owner must clamp an unbounded edit and a positive, oversized timeout.
    private static void restrict(GameTestHelper test, Player actor, ServerPlayer player, LocalSession session) {
        var api = WorldEdit.getInstance();
        var config = (CoreMcConfiguration) api.getConfiguration();
        var players = player.level().getServer().getPlayerList();
        int blocks = config.maxChangeLimit;
        int timeout = config.maxCalculationTimeout;
        boolean cheat = config.cheatMode;
        boolean creative = config.creativeEnable;
        session.setBlockChangeLimit(-1);
        session.setTimeout(Integer.MAX_VALUE);
        try {
            config.maxChangeLimit = 7;
            config.maxCalculationTimeout = 73;
            config.cheatMode = false;
            config.creativeEnable = false;
            players.deop(player.nameAndId());
            test.assertTrue(api.getSessionManager().get(actor) == session
                    && session.getBlockChangeLimit() == 7 && session.getTimeout() == 73,
                    "Permission loss did not clamp the live limits");
        } finally {
            config.maxChangeLimit = blocks;
            config.maxCalculationTimeout = timeout;
            config.cheatMode = cheat;
            config.creativeEnable = creative;
            players.op(player.nameAndId(), Optional.of(LevelBasedPermissionSet.OWNER), Optional.empty());
        }
    }

    @SuppressWarnings("deprecation")
    private static void dimensions(GameTestHelper test, Player actor, ServerPlayer player, LocalSession session) {
        var home = player.level();
        var server = home.getServer();
        var other = server.getLevel(net.minecraft.world.level.Level.NETHER);
        test.assertTrue(other != null && other != home, "Need a second dimension for session policies");
        var origin = player.position();
        float yaw = player.getYRot();
        float pitch = player.getXRot();
        var customZone = ZoneId.of("America/New_York");
        server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "/we tz Asia/Kathmandu");
        server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "/worldedit tz Invalid/Zone");
        test.assertTrue(session.getTimeZone().equals(ZoneId.of("Asia/Kathmandu")), "Command time zone lost");
        session.setTimezone(customZone);
        var snapshot = SnapshotInfo.create(FileSystemSnapshotDatabase.createUri("backup/雪%2F"),
                Instant.EPOCH.atZone(customZone));
        session.setSnapshotExperimental(snapshot);
        int version = session.getCUIVersion();
        boolean cui = session.hasCUISupport();
        try {
            server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "//limit 23");
            server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "//timeout 112");
            test.assertTrue(session.getBlockChangeLimit() == 23 && session.getTimeout() == 112,
                    "Missing command settings on Java session");
            // A fresh session uses -1 internally. The public setter only
            // accepts negotiated, non-negative protocol versions.
            if (version >= 0) session.setCUIVersion(7);
            session.setCUISupport(true);
            session.setFastMode(true);
            test.assertTrue(session.getSideEffectSet() == SideEffectSet.none()
                    && !session.hasFastMode(), "Hidden network and POI effects must remain active");
            var onServer = server.getCommands();
            onServer.performPrefixedCommand(player.createCommandSourceStack(), "//perf off");
            var derived = session.getSideEffectSet();
            test.assertTrue(derived != SideEffectSet.none() && derived == session.getSideEffectSet(),
                    "A command-derived set must have stable, distinct identity");
            onServer.performPrefixedCommand(player.createCommandSourceStack(), "//perf lighting off");
            test.assertTrue(session.getSideEffectSet() == derived, "No-op replaced the immutable set");
            session.setFastMode(true);
            test.assertTrue(session.getSideEffectSet() == SideEffectSet.none(), "Missed same-bit preset");
            var custom = SideEffectSet.none().with(SideEffect.LIGHTING, SideEffect.State.DELAYED);
            session.setSideEffectSet(custom);
            test.assertTrue(session.getSideEffectSet() == custom, "Lost immutable API side effects");
            session.setPlaceAtPos1(true);
            server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "//gmask #existing");
            var before = session.getMask();
            player.teleportTo(other, 0.5, 90, 0.5, Set.of(), yaw, pitch, true);
            test.assertTrue(player.level() == other && WorldEdit.getInstance().getSessionManager().get(actor) == session,
                    "Lost the actor session across dimensions");
            test.assertTrue(before != null && session.getMask() == before, "Dimension changed the global mask");
            server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "//gmask");
            String zone = SessionZone.read(player.getUUID().toString());
            test.assertTrue(session.getSnapshotExperimental() == snapshot, "Dimension lost the selected snapshot");
            test.assertTrue(session.getTimeZone() == customZone && zone.equals(customZone.getId()),
                    "Dimension changed the snapshot time zone");
            long expected = Instant.parse("2024-03-10T07:30:00Z").getEpochSecond();
            test.assertTrue(SnapshotTime.boundary(zone, "date 2024 3 10 9000").startsWith(expected + "\n"),
                    "Spring gap lost JVM time zone rules");
            server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "//perf neighbors on");
            test.assertTrue(session.getBlockChangeLimit() == 23 && session.getTimeout() == 112,
                    "Switched dimensions without retaining limits");
            server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "/toggleplace");
            test.assertTrue(!session.isPlaceAtPos1(), "Other dimension lost the original placement");
            restrict(test, actor, player, session);
            var away = session.getSideEffectSet();
            test.assertTrue(away.getState(SideEffect.LIGHTING) == SideEffect.State.DELAYED
                    && away.shouldApply(SideEffect.NEIGHBORS)
                    && session.getReorderMode() == EditSession.ReorderMode.MULTI_STAGE,
                    "Away command reset the original session policy");
        } finally {
            if (player.level() != home) player.teleportTo(home, origin.x, origin.y, origin.z, Set.of(), yaw, pitch, true);
            boolean retained = session.getCUIVersion() == (version < 0 ? version : 7) && session.hasCUISupport();
            session.setCUISupport(cui);
            if (version >= 0) session.setCUIVersion(version);
            test.assertTrue(retained && player.level() == home, "Failed to restore the player or CUI state");
        }
        server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "//perf lighting on");
        test.assertTrue(session.getTimeZone() == customZone, "Stale time zone after return");
        test.assertTrue(session.getMask() == null, "Returning restored a replaced mask");
        test.assertTrue(!session.isPlaceAtPos1(), "Returning restored stale placement");
        test.assertTrue(session.getBlockChangeLimit() == 7 && session.getTimeout() == 73,
                "Returning to the original dimension restored pre-clamp settings");
        test.assertTrue(session.getSideEffectSet().shouldApply(SideEffect.NEIGHBORS)
                && session.getSideEffectSet().getState(SideEffect.LIGHTING) == SideEffect.State.ON,
                "Returning restored stale side effects");
    }

    @SuppressWarnings("deprecation")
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
            run.accept("//sel cuboid");
            EditingTest.batchNeighbors(test, run, at, session);
            session.clearHistory();
            session.setReorderMode(EditSession.ReorderMode.NONE);
            test.assertTrue(session.getReorderMode() == EditSession.ReorderMode.NONE, "Missed API mode");
            session.setReorderMode(EditSession.ReorderMode.MULTI_STAGE);
            dimensions(test, actor, player, session);
            var requested = session.getSideEffectSet();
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
            test.assertTrue(original.getBlockChangeLimit() == 7, "Brush bypassed the latest cap");
            test.assertTrue(original.isQueueEnabled(), "Brush did not inherit the API reorder mode");
            test.assertTrue(original.getSideEffectApplier() == requested, "Brush lost the session effects");
            session.setFastMode(false);
            session.setReorderMode(EditSession.ReorderMode.FAST);
            test.assertTrue(session.getReorderMode() == EditSession.ReorderMode.FAST, "Mode change was stale");

            run.accept("//sel cuboid");
            run.accept("//pos1 " + coordinates);
            run.accept("//pos2 " + coordinates);
            PlacementLive.run(test, actor, session, run, point);
            session.setBlockChangeLimit(0);
            run.accept("//set glass");
            test.assertTrue(level.getBlockState(at).is(Blocks.COBBLESTONE), "Command bypassed API limit");
            run.accept("//limit 7");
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
            raisedHistory(test, session, actor, run, at);
            richHistory(test, session, actor, run, at);
            pagedHistory(test, session, actor, run, at, coordinates);
            if (Boolean.getBoolean("rustfabric.worldedit.historyPages")) {
                largeHistory(test, session, actor, run, at, coordinates);
            }
            var detached = MaskLive.run(test, actor, session, run, at);

            session.remember(original);
            session.remember(original);
            test.assertTrue(session.undo(null, actor) == original && session.undo(null, actor) == original
                    && session.undo(null, actor) == null, "Repeated edit identity collapsed occurrences");
            run.accept("//clearhistory");
            test.assertTrue(session.redo(null, actor) == null, "Command clear left a public redo");
            failedReplay(test, session, actor);
            run.accept("//limit");
            run.accept("//timeout");
            var config = WorldEdit.getInstance().getConfiguration();
            test.assertTrue(session.getBlockChangeLimit() == config.defaultChangeLimit
                    && session.getTimeout() == config.calculationTimeout, "Failed to reset session limits");
            session.remember(original);
            session.setReorderMode(EditSession.ReorderMode.NONE);
            session.setFastMode(true);
            session.setPlaceAtPos1(true);
            sessions.remove(actor);
            test.assertTrue(sessions.get(actor).getMask() == null && MaskLive.rejected(detached, point),
                    "Retired command mask still active");
            test.assertTrue(sessions.get(actor).getSnapshotExperimental() == null, "Stale snapshot choice");
            test.assertTrue(sessions.get(actor).getTimeZone().equals(ZoneId.systemDefault())
                    && SessionZone.read(player.getUUID().toString()).isEmpty(), "Stale snapshot time zone");
            test.assertTrue(!sessions.get(actor).isPlaceAtPos1(), "Stale placement");
            test.assertTrue(sessions.get(actor).getSideEffectSet() == SideEffectSet.defaults(), "Stale side effects");
            test.assertTrue(sessions.get(actor).getReorderMode() == EditSession.ReorderMode.FAST,
                    "Replacement session retained an old mode");
            level.setBlockAndUpdate(at, Blocks.GLASS.defaultBlockState());
            run.accept("//undo");
            test.assertTrue(level.getBlockState(at).is(Blocks.GLASS), "Replayed an edit from a retired session");
            test.assertTrue(sessions.get(actor).undo(null, actor) == null, "A replacement inherited detached edits");
            retireDuringReplay(test, actor, run, coordinates, at);
        } finally {
            player.setItemInHand(InteractionHand.MAIN_HAND, hand);
            level.setBlockAndUpdate(at, previous);
        }
        System.out.println("RF_MASK API constants, callback order, dimensions, stale and off-thread views OK");
        System.out.println("RF_SNAPSHOT_POLICY snapshot identity, dimensions, busy guard and retirement OK");
        System.out.println("RF_TIMEZONE command, API, daylight saving, dimensions and retirement OK");
        System.out.println("RF_LIMITS command, API, permission cap, dimensions and reset OK");
        System.out.println("RF_EFFECTS API fast mode, perf, brush and CUI across dimensions OK");
        System.out.println("RF_REORDER command and brush share mode, nested write rejected, retirement OK");
        System.out.println("RF_HISTORY brush and native undo, console ownership, API identity, branch and retirement OK");
    }
}
