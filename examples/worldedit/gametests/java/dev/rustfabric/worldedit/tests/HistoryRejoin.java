// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.mojang.authlib.GameProfile;
import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.CuiEvents;
import dev.rustfabric.worldedit.HistoryWorld;
import net.minecraft.server.permissions.PermissionSet;
import dev.rustfabric.worldedit.SelectionOverlay;
import io.netty.channel.embedded.EmbeddedChannel;
import java.util.UUID;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.game.ClientboundBlockEntityDataPacket;
import net.minecraft.network.protocol.game.ClientboundBlockUpdatePacket;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.world.level.block.Blocks;

/** Keep the actor key through a short disconnect without keeping the old connection. */
final class HistoryRejoin {
    private HistoryRejoin() {}

    static void run(GameTestHelper test, ServerPlayer moderator) throws Exception {
        var api = WorldEdit.getInstance();
        var sessions = api.getSessionManager();
        var adapter = FabricAdapter.get();
        var level = test.getLevel();
        var server = level.getServer();
        var players = server.getPlayerList();
        var profile = new GameProfile(UUID.randomUUID(), "RFRejoin");
        var point = test.absolutePos(new BlockPos(2, 2, 2));
        var before = level.getBlockState(point);
        var admin = moderator.createCommandSourceStack();
        LocalSession first = null;
        ServerPlayer previous = null;
        EditSession original = null;
        try (var mixed = new HistoryEntities(test, point.offset(1, 0, 0))) {
            level.setBlockAndUpdate(point, Blocks.STONE.defaultBlockState());
            for (int attempt = 0; attempt < 2; attempt++) {
                var cookie = CommonListenerCookie.createInitial(profile, false);
                var player = new ServerPlayer(server, level, profile, cookie.clientInformation());
                var wire = new Connection(PacketFlow.SERVERBOUND);
                var channel = new EmbeddedChannel(wire);
                boolean reconnect = false;
                try {
                    players.placeNewPlayer(wire, player, cookie);
                    test.assertTrue(!FabricWorldEdit.canExpire(server, player.getUUID().toString()),
                        "A connected player was eligible for retirement");
                    var actor = adapter.fromNativePlayer(player);
                    try {
                        var session = sessions.get(actor);
                        if (attempt == 0) {
                            first = session;
                            previous = player;
                            boolean owned = FabricWorldEdit.getPlatform().getCapabilities()
                                .containsKey(Capability.WORLDEDIT_CUI);
                            test.assertTrue(!session.hasCUISupport() && !CuiEvents.send(player, "s|cuboid"),
                                "Unnegotiated CUI session");
                            var command = player.createCommandSourceStack();
                            test.assertTrue(HistoryWorld.actor(level, "RFRejoin", UUID.randomUUID().toString()).isEmpty(),
                                    "Name collision with a cached actor was not rejected");
                            test.assertTrue(HistoryWorld.actor(level, "another", profile.id().toString()).isEmpty(),
                                    "Connected actor matched a stale offline name");
                            server.getCommands().performPrefixedCommand(command, "/we trace active");
                            test.assertTrue(session.isTracingActions(), "Trace command did not reach the API");
                            session.setTracingActions(false);
                            server.getCommands().performPrefixedCommand(command, "/we trace");
                            test.assertTrue(session.isTracingActions(), "Trace API did not reach the command");
                            session.setTracingActions(false);
                            System.out.println("RF_TRACE API and command agree");
                            overlay(test, actor, session, player, channel, point);
                            if (owned) {
                                server.getCommands().performPrefixedCommand(player.createCommandSourceStack(), "/we cui");
                                test.assertTrue(session.hasCUISupport() && session.getCUIVersion() == -1,
                                    "Manual command did not reach the live session");
                                System.out.println("RF_CUI manual negotiation reached live session");
                            }
                            session.setCUISupport(true);
                            session.setCUIVersion(7);
                            test.assertTrue(!CuiEvents.send(player, "s|ellipsoid"),
                                "Local version bypassed the transport's version check");
                            mixed.cut(admin, player, actor, session);
                            session.setDefaultRegionSelector(RegionSelectorType.EXTENDING_CUBOID);
                            try (var edit = api.newEditSession(adapter.fromNativeWorld(level))) {
                                edit.setBlock(adapter.adapt(point), BlockTypes.DIRT.getDefaultState());
                                session.remember(edit);
                                original = edit;
                            }
                            test.assertTrue(level.getBlockState(point).is(Blocks.DIRT), "Missing edit before disconnect");
                            reconnect = true;
                        } else {
                            test.assertTrue(session == first, "The reconnect grace period lost the session");
                            test.assertTrue(!session.hasCUISupport() && session.getCUIVersion() == -1
                                    && session.getDefaultRegionSelector() == RegionSelectorType.EXTENDING_CUBOID,
                                    "The session did not distinguish connection state from saved preferences");
                            session.setCUISupport(true);
                            session.setCUIVersion(8);
                            test.assertTrue(!CuiEvents.send(player, "s|cuboid") && CuiEvents.version(previous) < -1,
                                "A replacement inherited the former connection's negotiation");
                            test.assertTrue(FabricWorldEdit.disconnect(previous).isEmpty() && session.getCUIVersion() == 8,
                                    "Late disconnect affected a replacement player");
                            FabricWorldEdit.refresh(server);
                            test.assertTrue(sessions.get(actor) == session && session.hasCUISupport()
                                    && session.getCUIVersion() == 8, "Tag refresh reset an active session");
                            server.getCommands().performPrefixedCommand(admin, "//undo 1 RFRejoin");
                            test.assertTrue(level.getBlockState(point).is(Blocks.STONE), "Moderator undo after rejoin");
                            test.assertTrue(session.redo(null, actor) == original
                                    && level.getBlockState(point).is(Blocks.DIRT), "The rejoined owner lost edit identity");
                            mixed.afterReconnect(actor, session, original);
                        }
                    } finally {
                        if (!reconnect) sessions.remove(actor);
                    }
                } finally {
                    try {
                        if (players.getPlayer(player.getUUID()) == player) players.remove(player);
                    } finally {
                        channel.finishAndReleaseAll();
                    }
                }
                test.assertTrue(FabricWorldEdit.canExpire(server, player.getUUID().toString()) == !reconnect,
                    "Disconnected actor retention did not follow the session");
                if (reconnect) {
                    test.assertTrue(!first.hasCUISupport() && first.getCUIVersion() == -1,
                            "Player leave did not discard the negotiated CUI protocol");
                    var denied = server.createCommandSourceStack(level).withPermission(PermissionSet.NO_PERMISSIONS);
                    var commands = server.getCommands();
                    commands.performPrefixedCommand(denied, "//undo 1 RFRejoin");
                    test.assertTrue(level.getBlockState(point).is(Blocks.DIRT), "Unauthorized cached undo");
                    commands.performPrefixedCommand(admin, "//undo 1 rfrejoin");
                    test.assertTrue(level.getBlockState(point).is(Blocks.DIRT), "Offline name was case folded");
                    commands.performPrefixedCommand(admin, "//undo 1 RFRejoin");
                    test.assertTrue(level.getBlockState(point).is(Blocks.STONE), "Missing cached moderator undo");
                    commands.performPrefixedCommand(admin, "//undo 1 RFRejoin");
                    mixed.restored();
                    commands.performPrefixedCommand(denied, "//redo 1 RFRejoin");
                    commands.performPrefixedCommand(admin, "//redo 1 RFRejoin");
                    mixed.removed();
                    commands.performPrefixedCommand(denied, "//redo 1 RFRejoin");
                    test.assertTrue(level.getBlockState(point).is(Blocks.STONE), "Unauthorized cached redo");
                    commands.performPrefixedCommand(admin, "//redo 1 RFRejoin");
                    test.assertTrue(level.getBlockState(point).is(Blocks.DIRT), "Missing cached moderator redo");
                    test.assertTrue(sessions.findByName("RFRejoin") == first && !first.hasCUISupport(),
                            "Cached replay changed or reactivated the session");
                } else {
                    server.getCommands().performPrefixedCommand(admin, "//undo 1 RFRejoin");
                    test.assertTrue(level.getBlockState(point).is(Blocks.DIRT), "Detached history was replayed");
                }
            }
        } finally {
            level.setBlockAndUpdate(point, before);
        }
        System.out.println("RF_EXPIRY connected, retained and detached actor gates OK");
        System.out.println("RF_IDLE disconnect, reconnect and stale leave OK");
        System.out.println("RF_HISTORY_REJOIN authorized cached undo, denial and edit identity OK");
    }

    private static void overlay(GameTestHelper test, Player actor, LocalSession session, ServerPlayer player,
                                EmbeddedChannel channel, BlockPos point) {
        var level = test.getLevel();
        var view = WorldEdit.getInstance().getPlatformManager().createProxyActor(actor);
        var corner = FabricAdapter.get().adapt(point.below(3));
        var selector = new CuboidRegionSelector(actor.getWorld(), corner, corner.add(1, 0, 0));
        session.setRegionSelector(actor.getWorld(), selector);
        // Place the synthetic camera so that the backing stone is precisely the marker anchor.
        player.snapTo(point.getX(), point.getY(), point.getZ() + 12);
        player.setYRot(0);
        player.setXRot(0);
        channel.runPendingTasks();
        channel.flush();
        int offset = channel.outboundMessages().size();
        session.setUseServerCUI(true);
        session.dispatchCUISelection(view);
        test.assertTrue(level.getBlockState(point).is(Blocks.STONE), "Overlay wrote a real block");
        // Clear through the same helper that serves Rust commands, then disable from the public API.
        SelectionOverlay.update(level, player.getUUID().toString(), 0, 0, 0, 0, 0, 0);
        session.setUseServerCUI(false);
        session.updateServerCUI(view);
        channel.runPendingTasks();
        channel.flush();
        var packets = channel.outboundMessages().stream().skip(offset)
            .filter(value -> value instanceof ClientboundBlockUpdatePacket
                || value instanceof ClientboundBlockEntityDataPacket).toList();
        test.assertTrue(packets.size() == 3
            && packets.get(0) instanceof ClientboundBlockUpdatePacket set && set.getPos().equals(point)
            && set.getBlockState().is(Blocks.STRUCTURE_BLOCK)
            && packets.get(1) instanceof ClientboundBlockEntityDataPacket data && data.getPos().equals(point)
            && data.getTag().getIntOr("sizeX", -1) == 2
            && packets.get(2) instanceof ClientboundBlockUpdatePacket clear && clear.getPos().equals(point)
            && clear.getBlockState().is(Blocks.STONE), "Unexpected overlay packets " + packets);
        test.assertTrue(session.getRegionSelector(actor.getWorld()) == selector, "Overlay changed selection");
        System.out.println("RF_OVERLAY proxy packet pair and command cleanup OK");
    }
}
