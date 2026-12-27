// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.tool.InvalidToolBindException;
import com.sk89q.worldedit.command.tool.NavigationWand;
import com.sk89q.worldedit.command.tool.SelectionWand;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.coremc.internal.CoreMcWorld;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.SessionIdleEvent;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.world.item.ItemType;
import dev.rustfabric.worldedit.IdleScope;
import dev.rustfabric.worldedit.PlacementValues;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;
import java.util.UUID;

/** In-memory owner sessions. Only the session key is retained from the caller. */
public class SessionManager {
    public static int EXPIRATION_GRACE = 10 * 60 * 1000;
    private static final int FLUSH_PERIOD = 30_000;

    private static final class Stored {
        final SessionKey key;
        final LocalSession session;
        boolean idle;
        boolean checking;
        long lastActive = System.currentTimeMillis();

        Stored(SessionKey key, SessionOwner owner) {
            this.key = key;
            if (owner instanceof CoreMcPlayer player) {
                var live = player.getPlayer();
                session = new CommandSession(live.level().getServer(), live.getUUID());
            } else if (key instanceof CoreMcPlayer.SessionKeyImpl && owner instanceof Player proxy
                    && proxy.getLocation().getExtent() instanceof CoreMcWorld world) {
                // A proxy's editing world can belong to another platform. Its location
                // and detached session key still come from the original player.
                session = new CommandSession(world.getWorld().getServer(), key.getUniqueId());
            } else {
                session = new LocalSession();
            }
        }

        void detach() {
            if (session instanceof CommandSession live) live.detach();
        }
    }

    private final WorldEdit worldEdit;
    private final Map<UUID, Stored> sessions = new HashMap<>();
    private long nextSweep;
    private boolean sweeping;

    private boolean registered;

    @SuppressWarnings("this-escape")
    public SessionManager(WorldEdit worldEdit) {
        this.worldEdit = Objects.requireNonNull(worldEdit);
        subscribe();
    }

    private void subscribe() {
        if (registered) return;
        worldEdit.getEventBus().register(this);
        registered = true;
    }

    @Subscribe
    public synchronized void onSessionIdle(SessionIdleEvent event) {
        var stored = sessions.get(getKey(event.getKey()));
        if (stored != null && !stored.idle && IdleScope.current(event)) {
            stored.idle = true;
            stored.session.onIdle();
        }
    }

    protected UUID getKey(SessionOwner owner) { return getKey(owner.getSessionKey()); }
    protected UUID getKey(SessionKey key) { return key.getUniqueId(); }

    /** Call from an owner-thread maintenance hook. Lookups also check every 30 seconds. */
    public synchronized void maintain() {
        if (sweeping) return;
        long now = System.currentTimeMillis();
        nextSweep = now + FLUSH_PERIOD;
        if (sessions.isEmpty()) return;
        sweeping = true;
        try {
            // isActive may remove an owner and create a new session for the same UUID.
            new HashMap<>(sessions).forEach((id, stored) -> {
                if (sessions.get(id) != stored) return;
                if (stored.key.isActive()) stored.lastActive = now;
                else if (now - stored.lastActive > EXPIRATION_GRACE && sessions.remove(id, stored)) stored.detach();
            });
        } finally {
            sweeping = false;
        }
    }

    private void checkExpiry() {
        if (System.currentTimeMillis() >= nextSweep) maintain();
    }

    public synchronized boolean contains(SessionOwner owner) {
        checkExpiry();
        return sessions.containsKey(getKey(owner));
    }

    public synchronized LocalSession findByName(String name) {
        Objects.requireNonNull(name);
        checkExpiry();
        for (var stored : sessions.values()) {
            if (name.equals(stored.key.getName())) return stored.session;
        }
        return null;
    }

    public synchronized LocalSession getIfPresent(SessionOwner owner) {
        checkExpiry();
        var id = getKey(owner);
        var stored = sessions.get(id);
        if (stored != null && stored.idle && !stored.checking) {
            stored.checking = true;
            try {
                // The general session-key cache may be one maintenance interval
                // behind a real reconnect. The live wrapper validates its thread.
                if (owner instanceof CoreMcPlayer actor) {
                    var player = actor.getPlayer();
                    if (player.level().getServer().getPlayerList().getPlayer(id) == player) stored.idle = false;
                } else if (stored.key.isActive()) {
                    stored.idle = false;
                }
            } finally {
                stored.checking = false;
            }
            // isActive may remove or replace the same owner.
            stored = sessions.get(id);
        }
        return stored == null ? null : stored.session;
    }

    private static boolean restricted(SessionOwner owner, String permission, int current, int cap) {
        // Keep negative (unbounded) values intact until a finite cap actually applies.
        return cap >= 0 && PlacementValues.limit(false, current, cap) != current
            && !owner.hasPermission(permission);
    }

    public synchronized LocalSession get(SessionOwner owner) {
        var session = getIfPresent(owner);
        var config = worldEdit.getConfiguration();
        var key = owner.getSessionKey();
        if (session == null) {
            subscribe();
            var id = getKey(owner);
            var stored = sessions.get(id);
            if (stored == null) {
                stored = new Stored(key, owner);
                stored.session.setConfiguration(config);
                stored.session.setBlockChangeLimit(config.defaultChangeLimit);
                stored.session.setTimeout(config.calculationTimeout);
                install(stored.session, config.wandItem, false);
                install(stored.session, config.navigationWand, true);
                stored.session.compareAndResetDirty();
                // A location callback can re-enter with the base actor first.
                var existing = sessions.putIfAbsent(id, stored);
                if (existing != null) {
                    stored.detach();
                    stored = existing;
                } else {
                    var created = stored.session;
                    if (created instanceof CommandSession live) live.attach();
                    Request.applyIfPresent(request -> request.setSession(created));
                }
            }
            session = stored.session;
        }
        if (restricted(owner, "worldedit.limit.unrestricted", session.getBlockChangeLimit(), config.maxChangeLimit)) {
            session.setBlockChangeLimit(config.maxChangeLimit);
        }
        if (restricted(owner, "worldedit.timeout.unrestricted", session.getTimeout(), config.maxCalculationTimeout)) {
            session.setTimeout(config.maxCalculationTimeout);
        }
        if (!(owner instanceof Locatable)) {
            session.setPlacement(new Placement(PlacementType.POS1, BlockVector3.ZERO));
        }
        return session;
    }

    public synchronized void remove(SessionOwner owner) {
        var removed = sessions.remove(getKey(owner));
        if (removed != null) removed.detach();
    }
    public synchronized void clear() {
        sessions.values().forEach(Stored::detach);
        sessions.clear();
    }
    public synchronized void unload() {
        clear();
        if (registered) {
            worldEdit.getEventBus().unregister(this);
            registered = false;
        }
    }

    private static void install(LocalSession session, String id, boolean navigation) {
        var item = ItemType.REGISTRY.get(id);
        if (item == null) return;
        try {
            session.setTool(item, navigation ? new NavigationWand() : new SelectionWand());
        } catch (InvalidToolBindException invalid) {
            System.getLogger(SessionManager.class.getName()).log(System.Logger.Level.WARNING,
                "Cannot bind a wand to block item {0}", id);
        }
    }
}
