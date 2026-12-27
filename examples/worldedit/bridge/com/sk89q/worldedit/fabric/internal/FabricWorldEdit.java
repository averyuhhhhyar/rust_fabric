// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.fabric.internal;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcPlatform;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.event.platform.SessionIdleEvent;
import com.sk89q.worldedit.session.SessionManager;
import dev.rustfabric.worldedit.ClipboardLink;
import dev.rustfabric.worldedit.IdleScope;
import dev.rustfabric.worldedit.SessionFiles;
import dev.rustfabric.worldedit.ToolInput;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.util.UUID;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;

/** Entry points called by the ordered Rust Fabric lifecycle callbacks. */
public final class FabricWorldEdit {
    private FabricWorldEdit() {}

    private static final class Holder {
        static final FabricPlatform INSTANCE = new FabricPlatform(FabricLoader.getInstance());
    }

    public static CoreMcPlatform getPlatform() { return Holder.INSTANCE; }
    public static String configRoot() { return FabricLoader.getInstance().getConfigDir().toString(); }
    public static void starting(MinecraftServer server, boolean cui) { Holder.INSTANCE.starting(server, cui); }
    public static void started(MinecraftServer server) { Holder.INSTANCE.started(server); }
    public static boolean tickDue(MinecraftServer server) { return Holder.INSTANCE.tickDue(server); }
    public static int tick(MinecraftServer server) {
        return Holder.INSTANCE.tick(server) ? Math.max(0, SessionManager.EXPIRATION_GRACE) : -1;
    }
    public static boolean canExpire(MinecraftServer server, String identity) {
        return Holder.INSTANCE.canExpire(server, UUID.fromString(identity));
    }
    public static void refresh(MinecraftServer server) { Holder.INSTANCE.refresh(server); }
    public static void stop(MinecraftServer server) { Holder.INSTANCE.stop(server); }

    // No JVM session or tool initialization for a new player without a file.
    public static String connected(ServerPlayer player) {
        var platform = Holder.INSTANCE;
        var id = player.getUUID();
        var players = player.level().getServer().getPlayerList();
        if (!platform.currentOrRemoved(player) || players.getPlayer(id) != player) return "";
        restore(platform, player);
        return platform.currentOrRemoved(player) && players.getPlayer(id) == player ? id.toString() : "";
    }

    private static void restore(FabricPlatform platform, ServerPlayer player) {
        var root = platform.getConfiguration().getWorkingDirectoryPath();
        try {
            var file = SessionFiles.file(root.resolve("sessions"), player.getUUID());
            if (!Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS)) return;
        } catch (IOException | IllegalArgumentException unavailable) {
            return;
        }
        WorldEdit.getInstance().getSessionManager().get(platform.getAdapter().fromNativePlayer(player));
    }

    public static void preferenceChanged(ServerLevel level, String identity) {
        session(level, identity);
    }

    public interface Profile {
        void rememberDraw(boolean enabled);
        void rememberScript(String name);
    }

    public static void drawChanged(ServerLevel level, String identity, boolean enabled) {
        if (session(level, identity) instanceof Profile profile) profile.rememberDraw(enabled);
    }

    public static void scriptChanged(ServerLevel level, String identity, String name) {
        if (session(level, identity) instanceof Profile profile) profile.rememberScript(name);
    }

    public static void wandChanged(ServerLevel level, String identity, String item, int action) {
        if (session(level, identity) instanceof ToolInput.Owner owner) owner.rememberWand(item, action);
    }

    public static boolean synchronizeClipboard(ServerLevel level, String id, long generation, boolean after) {
        return session(level, id) instanceof ClipboardLink.Owner owner
                && owner.synchronizeClipboard(generation, after);
    }

    private static LocalSession session(ServerLevel level, String identity) {
        var server = level.getServer();
        if (!server.isSameThread()) throw new IllegalStateException("Server thread required");
        var player = server.getPlayerList().getPlayer(UUID.fromString(identity));
        var platform = Holder.INSTANCE;
        if (player == null || !platform.currentOrRemoved(player)) return null;
        var owner = platform.getAdapter().fromNativePlayer(player);
        var sessions = WorldEdit.getInstance().getSessionManager();
        var current = sessions.getIfPresent(owner);
        return current == null ? sessions.get(owner) : current;
    }

    public static String disconnect(ServerPlayer player) {
        return disconnect(player, false);
    }

    // Called once by the Rust leave handler. Capture the same detached name
    // as the idle event, before callbacks can replace the visible player.
    public static String departure(ServerPlayer player) {
        return disconnect(player, true);
    }

    private static String disconnect(ServerPlayer player, boolean includeName) {
        var key = new CoreMcPlayer.SessionKeyImpl(player);
        boolean current = IdleScope.post(WorldEdit.getInstance().getEventBus(), new SessionIdleEvent(key),
            () -> Holder.INSTANCE.currentOrRemoved(player));
        if (!current) return "";
        String id = key.getUniqueId().toString();
        if (!includeName) return id;
        String name = key.getName();
        if (name.length() > 1024 || !java.nio.charset.StandardCharsets.UTF_8.newEncoder().canEncode(name)) name = "";
        return id + "\n" + name;
    }

    public static void reload() { Holder.INSTANCE.reload(); }
}
