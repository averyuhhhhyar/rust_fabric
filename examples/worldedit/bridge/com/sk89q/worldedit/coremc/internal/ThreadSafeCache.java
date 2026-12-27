// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import java.util.HashSet;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CopyOnWriteArraySet;
import net.minecraft.server.MinecraftServer;

/** Session keys need only immutable player IDs, including between server ticks. */
public class ThreadSafeCache {
    private static final ThreadSafeCache INSTANCE = new ThreadSafeCache();
    private volatile Set<UUID> onlineIds = new CopyOnWriteArraySet<>();
    private long lastRefresh;

    public static ThreadSafeCache getInstance() { return INSTANCE; }
    public Set<UUID> getOnlineIds() { return onlineIds; }

    public void clear() {
        onlineIds.clear();
        lastRefresh = 0;
    }

    /** Check only on the same thread that updates the cache. */
    public boolean refreshDue(MinecraftServer server) {
        if (server == null) return false;
        if (!server.isSameThread()) throw new IllegalStateException("Server thread required");
        return due(System.currentTimeMillis());
    }

    private boolean due(long now) {
        return now - lastRefresh > 30_000;
    }

    public void onEndTick(MinecraftServer server) {
        if (server == null) return;
        if (!server.isSameThread()) throw new IllegalStateException("Server thread required");
        long now = System.currentTimeMillis();
        if (!due(now)) return;
        var current = new HashSet<UUID>();
        for (var player : server.getPlayerList().getPlayers()) {
            if (player != null) current.add(player.getUUID());
        }
        onlineIds = new CopyOnWriteArraySet<>(current);
        lastRefresh = now;
    }
}
