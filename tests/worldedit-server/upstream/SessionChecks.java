package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.session.PlacementType;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.session.SessionManager;
import com.sk89q.worldedit.session.SessionOwner;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.function.IntSupplier;

/** Run with -ea. Every platform callback here is synchronous on the owner thread. */
public final class SessionChecks {
    private SessionChecks() {}

    private static final class Key implements SessionKey {
        private final UUID id;
        private final Thread owner = Thread.currentThread();
        private Runnable beforeCheck = () -> {};
        private boolean active = true;

        Key(int number) { id = new UUID(0, number); }
        public UUID getUniqueId() { return id; }
        public String getName() { return "user-" + id.getLeastSignificantBits(); }
        public boolean isPersistent() { return false; }
        public boolean isActive() {
            if (Thread.currentThread() != owner) throw new AssertionError("background callback");
            beforeCheck.run();
            return active;
        }
    }

    private static Actor actor(Key key, List<String> queries, boolean[] override) {
        return (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[]{Actor.class},
            (self, method, args) -> switch (method.getName()) {
                case "getSessionKey" -> key;
                case "getUniqueId" -> key.getUniqueId();
                case "hasPermission" -> {
                    queries.add((String) args[0]);
                    yield override[0];
                }
                default -> throw new AssertionError(method);
            });
    }

    private static void exercise(SessionManager sessions, LocalConfiguration config) {
        var permissions = new ArrayList<String>();
        boolean[] bypass = {false};
        var key = new Key(1);
        SessionOwner actor = actor(key, permissions, bypass);
        IntSupplier timeout = () -> sessions.get(actor).getTimeout();
        assert !sessions.contains(actor) && sessions.getIfPresent(actor) == null;
        assert timeout.getAsInt() == 100 && permissions.isEmpty();
        var first = sessions.getIfPresent(actor);
        assert first.getPlacement().placementType() == PlacementType.POS1;
        var reconnect = actor(new Key(1), permissions, bypass);
        assert first == sessions.get(reconnect) && sessions.findByName("user-1") == first;
        first.setTimeout(-1);
        first.setBlockChangeLimit(Integer.MAX_VALUE);
        config.maxChangeLimit = 20;
        config.maxCalculationTimeout = 0;
        bypass[0] = true;
        assert timeout.getAsInt() == -1 && first.getBlockChangeLimit() == Integer.MAX_VALUE;
        var expected = List.of("worldedit.limit.unrestricted", "worldedit.timeout.unrestricted");
        assert permissions.equals(expected);
        permissions.clear();
        bypass[0] = false;
        assert timeout.getAsInt() == 0 && first.getBlockChangeLimit() == 20;
        assert permissions.equals(expected);
        permissions.clear();
        config.calculationTimeout = 17;
        config.maxCalculationTimeout = -1;
        first.setTimeout(Integer.MIN_VALUE);
        assert timeout.getAsInt() == Integer.MIN_VALUE && permissions.isEmpty();
        config.maxCalculationTimeout = 10;
        assert timeout.getAsInt() == 10;
        permissions.clear();
        assert timeout.getAsInt() == 10 && permissions.isEmpty();
        assert sessions.get(actor(new Key(2), permissions, bypass)) != first;
        config.maxCalculationTimeout = 300;
        int grace = SessionManager.EXPIRATION_GRACE;
        try {
            key.active = false;
            sessions.maintain();
            assert sessions.contains(actor);
            SessionManager.EXPIRATION_GRACE = -1;
            key.beforeCheck = () -> {
                sessions.remove(actor);
                assert sessions.get(reconnect) != first;
                sessions.maintain();
            };
            sessions.maintain();
            assert sessions.contains(actor) && timeout.getAsInt() == 17;
            var offline = new Key(3);
            offline.active = false;
            var other = actor(offline, permissions, bypass);
            sessions.get(other);
            sessions.maintain();
            assert !sessions.contains(other);
            sessions.clear();
            assert sessions.findByName("user-1") == null;
            sessions.get(actor);
            sessions.unload();
            assert !sessions.contains(actor);
        } finally {
            SessionManager.EXPIRATION_GRACE = grace;
        }
    }

    public static void main(String[] args) {
        var config = new LocalConfiguration() {
            @Override public void load() { throw new AssertionError("unexpected reload"); }
        };
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion" -> "1";
                case "getConfiguration" -> config;
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL);
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        var edit = WorldEdit.getInstance();
        var manager = edit.getPlatformManager();
        manager.register(platform);
        try {
            edit.getEventBus().post(new PlatformsRegisteredEvent());
            exercise(edit.getSessionManager(), config);
        } finally {
            edit.getSessionManager().unload();
            manager.unregister(platform);
        }
    }
}
