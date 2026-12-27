// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.tool.InvalidToolBindException;
import com.sk89q.worldedit.command.tool.NavigationWand;
import com.sk89q.worldedit.command.tool.SelectionWand;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.coremc.internal.CoreMcWorld;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.ConfigurationLoadEvent;
import com.sk89q.worldedit.event.platform.SessionIdleEvent;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.world.item.ItemType;
import dev.rustfabric.worldedit.IdleScope;
import dev.rustfabric.worldedit.PlacementValues;
import dev.rustfabric.worldedit.SessionPreferences;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;

/** Session lifetimes are owned by the server thread. Only detached settings
 * reach the asynchronous writer. */
public class SessionManager {
    public static int EXPIRATION_GRACE = 10 * 60 * 1000;
    private static final int FLUSH_PERIOD = 30_000;

    private static final class Stored {
        final SessionKey key;
        final LocalSession session;
        SessionPreferences profile;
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

        void initialize(LocalConfiguration config, SessionPreferences.Loaded saved) {
            session.setConfiguration(config);
            session.setBlockChangeLimit(config.defaultChangeLimit);
            session.setTimeout(config.calculationTimeout);
            String wand = null;
            String navigation = null;
            if (saved != null) {
                profile = saved.profile();
                var properties = saved.settings();
                if (properties != null) {
                    properties.setConfiguration(config);
                    session.setLastScript(properties.getLastScript());
                    session.setUseServerCUI(properties.shouldUseServerCUI());
                    var selector = properties.getDefaultRegionSelector();
                    if (selector != null) session.setDefaultRegionSelector(selector);
                    session.postLoad();
                    if (!properties.isWandItemDefault()) wand = properties.getWandItem();
                    if (!properties.isNavWandItemDefault()) navigation = properties.getNavWandItem();
                }
            }
            install(session, wand, config.wandItem, false);
            install(session, navigation, config.navigationWand, true);
            session.compareAndResetDirty();
            if (profile != null) profile.initialized(session);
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
    private boolean clearing;
    private Path directory;
    private CompletableFuture<Void> writer = CompletableFuture.completedFuture(null);
    private Set<UUID> pending = Set.of();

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
    public synchronized void onConfigurationLoad(ConfigurationLoadEvent event) {
        directory = directory(event.getConfiguration());
    }

    // The Fabric platform supplies an absolute, local working directory.
    // A directory-less embedded platform must never write into the process cwd.
    private static Path directory(LocalConfiguration config) {
        Path root = config.getWorkingDirectoryPath();
        return root != null && root.isAbsolute() ? root.resolve("sessions") : null;
    }

    private SessionPreferences.Loaded load(LocalConfiguration config, SessionKey key, UUID id) {
        if (directory == null) directory = directory(config);
        if (directory == null || !key.isPersistent()) return null;
        if (pending.contains(id)) writer.join();
        return SessionPreferences.open(directory, id);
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
        if (clearing || sweeping || !writer.isDone()) return;
        long now = System.currentTimeMillis();
        nextSweep = now + FLUSH_PERIOD;
        if (sessions.isEmpty()) return;
        sweeping = true;
        try {
            var writes = collect(now, false);
            if (!writes.isEmpty()) {
                pending = Set.copyOf(writes.keySet());
                // At most one outstanding batch. The closure owns no session map.
                writer = CompletableFuture.runAsync(() -> writes.values().forEach(Runnable::run));
            } else {
                pending = Set.of();
            }
        } finally {
            sweeping = false;
        }
    }

    private record Candidate(UUID id, Stored stored, boolean save, boolean expire) {}

    private Map<UUID, Runnable> collect(long now, boolean all) {
        // A key may replace an owner or even unload the manager. Finish all
        // callbacks before resetting a dirty bit or reserving an async write.
        var candidates = new ArrayList<Candidate>();
        new HashMap<>(sessions).forEach((id, stored) -> {
            if (sessions.get(id) != stored) return;
            boolean expire = false;
            if (!all) {
                boolean active = stored.key.isActive();
                if (sessions.get(id) != stored) return;
                if (active) stored.lastActive = now;
                else if (now - stored.lastActive <= EXPIRATION_GRACE) return;
                else expire = true;
            }
            boolean save = stored.profile != null && stored.key.isPersistent();
            if (save || expire) candidates.add(new Candidate(id, stored, save, expire));
        });
        var writes = new HashMap<UUID, Runnable>();
        for (var candidate : candidates) {
            var stored = candidate.stored();
            var id = candidate.id();
            if (sessions.get(id) != stored) continue;
            if (candidate.save()) capture(writes, id, stored);
            if (candidate.expire() && sessions.remove(id, stored)) stored.detach();
        }
        return writes;
    }

    private static void capture(Map<UUID, Runnable> writes, UUID id, Stored stored) {
        try {
            var update = stored.profile.capture(stored.session);
            if (update != null) writes.put(id, update);
        } catch (IllegalStateException unavailable) {
            // A nested command can hold its own selection during a forced sweep.
            System.getLogger(SessionManager.class.getName()).log(System.Logger.Level.WARNING,
                "Unable to read active session settings. Keeping the previous file.");
        }
    }

    private void checkExpiry() {
        if (System.currentTimeMillis() >= nextSweep) maintain();
    }

    public synchronized boolean contains(SessionOwner owner) {
        checkExpiry();
        return sessions.containsKey(getKey(owner));
    }

    /** Owner-thread check after maintenance. Do not re-enter a session callback here. */
    public synchronized boolean retainsSession(UUID id) {
        return sessions.containsKey(id);
    }

    public synchronized LocalSession findByName(String name) {
        Objects.requireNonNull(name);
        checkExpiry();
        for (var entry : new HashMap<>(sessions).entrySet()) {
            var stored = entry.getValue();
            if (sessions.get(entry.getKey()) != stored) continue;
            if (name.equals(stored.key.getName()) && sessions.get(entry.getKey()) == stored) {
                return stored.session;
            }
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
            if (!stored.idle && sessions.get(id) == stored && stored.session instanceof CommandSession live) {
                live.resumeCui();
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
                stored.initialize(config, load(config, key, id));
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
        if (clearing) return;
        clearing = true;
        try {
            writer.join();
            pending = Set.of();
            var writes = collect(0, true);
            // Also retire owners installed by a persistence callback while
            // the snapshot was being inspected. They must not survive unload.
            for (var stored : sessions.values()) stored.detach();
            sessions.clear();
            // A server can immediately reopen this directory after unload.
            writes.values().forEach(Runnable::run);
        } finally {
            clearing = false;
        }
    }
    public synchronized void unload() {
        clear();
        directory = null;
        if (registered) {
            worldEdit.getEventBus().unregister(this);
            registered = false;
        }
    }

    private static void install(LocalSession session, String saved, String fallback, boolean navigation) {
        var item = saved == null || !saved.equals(saved.toLowerCase(Locale.ROOT))
            ? null : ItemType.REGISTRY.get(saved);
        if (item == null) item = ItemType.REGISTRY.get(fallback);
        if (item == null) return;
        try {
            session.setTool(item, navigation ? new NavigationWand() : new SelectionWand());
        } catch (InvalidToolBindException invalid) {
            System.getLogger(SessionManager.class.getName()).log(System.Logger.Level.WARNING,
                "Cannot bind a wand to block item {0}", item.id());
        }
    }
}
