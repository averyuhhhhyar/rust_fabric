// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.fabric.internal;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcPlatform;
import com.sk89q.worldedit.coremc.internal.ThreadSafeCache;
import com.sk89q.worldedit.coremc.internal.VanillaPermissionsProvider;
import com.sk89q.worldedit.event.platform.ConfigurationLoadEvent;
import com.sk89q.worldedit.event.platform.PlatformReadyEvent;
import com.sk89q.worldedit.event.platform.PlatformUnreadyEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import java.util.UUID;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;

/** The native listener owns the Fabric subscription. One active server per class loader. */
final class FabricPlatform extends CoreMcPlatform {
    private static final long SESSION_INTERVAL = 30_000_000_000L;

    private boolean ready;
    private boolean bound;
    private long nextMaintenance;

    FabricPlatform(FabricLoader loader) {
        super(loader.getConfigDir().resolve("worldedit").toAbsolutePath().normalize(),
            loader.getModContainer("worldedit").orElseThrow().getMetadata().getVersion().getFriendlyString());
        setPermissionsProvider(new FabricPermissionsProvider(new VanillaPermissionsProvider(this)));
    }

    @Override public FabricAdapter getAdapter() { return FabricAdapter.get(); }
    @Override public String getPlatformName() { return "Fabric-Official"; }
    @Override public String id() { return "enginehub:fabric"; }

    void starting(MinecraftServer server, boolean cui) {
        attach(server, cui);
        try {
            var edit = WorldEdit.getInstance();
            edit.getPlatformManager().register(this);
            edit.getEventBus().post(new PlatformsRegisteredEvent());
        } catch (RuntimeException | Error failure) {
            stop(server);
            throw failure;
        }
    }

    void started(MinecraftServer server) {
        if (!owns(server) || ready) return;
        try {
            var edit = WorldEdit.getInstance();
            var manager = edit.getPlatformManager();
            getRegistries().registerTypes();
            reload();
            edit.getEventBus().post(new ConfigurationLoadEvent(getConfiguration()));
            if (isHookingEvents() && manager.queryCapability(Capability.WORLD_EDITING) == this) {
                enableStateIds();
                bound = true;
            }
            nextMaintenance = System.nanoTime() + SESSION_INTERVAL;
            ready = true;
            edit.getEventBus().post(new PlatformReadyEvent(this));
        } catch (RuntimeException | Error failure) {
            stop(server);
            throw failure;
        }
    }

    boolean currentOrRemoved(ServerPlayer player) {
        MinecraftServer server = player.level().getServer();
        if (!ready || !owns(server)) return false;
        var active = server.getPlayerList().getPlayer(player.getUUID());
        return active == null || active == player;
    }

    void refresh(MinecraftServer server) {
        if (owns(server) && ready) getRegistries().refreshTags();
    }

    // Preserve the cache's wall clock and the session manager's monotonic
    // deadline. Either may need servicing on a server with no players.
    boolean tickDue(MinecraftServer server) {
        return owns(server) && ready && (ThreadSafeCache.getInstance().refreshDue(server)
            || System.nanoTime() - nextMaintenance >= 0);
    }

    boolean canExpire(MinecraftServer server, UUID id) {
        return owns(server) && ready && server.getPlayerList().getPlayer(id) == null
            && !WorldEdit.getInstance().getSessionManager().retainsSession(id);
    }

    boolean tick(MinecraftServer server) {
        if (!owns(server) || !ready) return false;
        ThreadSafeCache.getInstance().onEndTick(server);
        long now = System.nanoTime();
        if (now - nextMaintenance >= 0) {
            nextMaintenance = now + SESSION_INTERVAL;
            WorldEdit.getInstance().getSessionManager().maintain();
            return owns(server) && ready;
        }
        return false;
    }

    void stop(MinecraftServer server) {
        if (!owns(server)) return;
        boolean notify = ready;
        ready = false;
        try {
            var edit = WorldEdit.getInstance();
            edit.getSessionManager().unload();
            if (notify) edit.getEventBus().post(new PlatformUnreadyEvent(this));
        } finally {
            try {
                if (bound) {
                    BlockStateIdAccess.clear();
                    bound = false;
                }
                ThreadSafeCache.getInstance().clear();
                WorldEdit.getInstance().getPlatformManager().unregister(this);
            } finally {
                detach(server);
            }
        }
    }
}
