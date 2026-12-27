// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.lang.ref.WeakReference;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.server.level.ServerLevel;

/** A dimension key alone cannot identify the original WorldEdit undo target. */
public final class HistoryWorld {
    private HistoryWorld() {}

    private record Entry(WeakReference<ServerLevel> level, long token) {}
    private static final ArrayList<Entry> LEVELS = new ArrayList<>();
    private static long last;

    // CoreMcPlayer.SessionKeyImpl uses component text, which may differ
    // from the profile name. Do not guess between duplicate visible names.
    public static String actor(ServerLevel level, String name, String cached) {
        var server = level.getServer();
        if (!server.isSameThread() || !server.isRunning() || server.isStopped()
                || server.getLevel(level.dimension()) != level) return "";
        var players = server.getPlayerList();
        var online = List.copyOf(players.getPlayers());
        int match = -1;
        for (int i = 0; i < online.size(); i++) {
            if (name.equals(online.get(i).getName().getString())) {
                if (match != -1) return "";
                match = i;
            }
        }
        // Name access may run mod code. Reject a changed connection list,
        // a collision, or a reconnect under a different name.
        if (!online.equals(players.getPlayers())) return "";
        if (!cached.isEmpty()) {
            return match == -1 && players.getPlayer(java.util.UUID.fromString(cached)) == null ? cached : "";
        }
        if (match == -1) return "";
        var player = online.get(match);
        if (player.connection == null || !player.connection.isAcceptingMessages()
                || player.connection.getPlayer() != player
                || players.getPlayer(player.getUUID()) != player) return "";
        return player.getUUID().toString();
    }

    public static long identify(ServerLevel level) {
        var server = level.getServer();
        if (!server.isSameThread() || !server.isRunning() || server.isStopped()
                || server.getLevel(level.dimension()) != level) {
            return 0;
        }
        // Compare references, not a modded equals() or a reusable identity hash.
        // No server calls inside the monitor, including while removing stale handles.
        synchronized (LEVELS) {
            for (int i = LEVELS.size() - 1; i >= 0; i--) {
                var entry = LEVELS.get(i);
                var value = entry.level().get();
                if (value == null) LEVELS.remove(i);
                else if (value == level) return entry.token();
            }
            if (last == Long.MAX_VALUE) return 0;
            long token = ++last;
            LEVELS.add(new Entry(new WeakReference<>(level), token));
            return token;
        }
    }
}
