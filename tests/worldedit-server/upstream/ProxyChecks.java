// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.NoCapablePlatformException;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.internal.cui.SelectionShapeEvent;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.eventbus.EventHandler;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/** Compile once against the release and compare unmodified calls under -ea on both classpaths. */
public final class ProxyChecks {
    private static final List<String> trace = new ArrayList<>();
    private static final World home = new NullWorld() {};
    private static final World edit = new NullWorld() {};
    private static final Location location = new Location(home, 32, -48, 17);
    private static final RuntimeException failed = new IllegalStateException("match");
    private static final SessionKey key = new SessionKey() {
        public UUID getUniqueId() { return new UUID(123L, 456L); }
        public String getName() { return "player"; }
        public boolean isPersistent() { return false; }
        public boolean isActive() { return true; }
    };
    private static Capability failure;
    private static boolean matched = true;

    private ProxyChecks() {}

    public static final class Listener {
        int calls;

        @Subscribe(priority = EventHandler.Priority.LATE)
        public void observe(PlatformsRegisteredEvent event) {
            if (WorldEdit.getInstance().getPlatformManager().isInitialized()) calls++;
        }
    }

    private static Player player(String role) {
        return (Player) Proxy.newProxyInstance(Player.class.getClassLoader(), new Class<?>[]{Player.class},
            (self, method, params) -> {
                String name = method.getName();
                trace.add(role + "." + name);
                return switch (name) {
                    case "getUniqueId" -> key.getUniqueId();
                    case "getName", "getDisplayName" -> role;
                    case "getSessionKey" -> key;
                    case "getWorld" -> home;
                    case "getLocation" -> location;
                    case "getGroups" -> new String[]{role};
                    case "hasPermission" -> role.equals("perm");
                    case "getItemInHand", "getInventoryBlockBag", "getGameMode", "sendAnnouncements",
                         "floatAt", "dispatchCUIEvent", "print", "printInfo", "printDebug", "printError" -> null;
                    default -> throw new AssertionError(method);
                };
            });
    }

    private static Platform platform(Capability role, Player delegate) {
        var config = new LocalConfiguration() { @Override public void load() {} };
        return (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(), new Class<?>[]{Platform.class},
            (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> role.name();
                case "getCapabilities" -> Map.of(role, Preference.NORMAL);
                case "getConfiguration" -> config;
                case "setGameHooksEnabled" -> null;
                case "getRegistries" -> BundledRegistries.getInstance();
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                case "matchPlayer", "matchWorld" -> {
                    trace.add(role.name());
                    if (role == failure) throw failed;
                    yield !matched ? null : role == Capability.WORLD_EDITING ? edit : delegate;
                }
                default -> throw new AssertionError(method);
            });
    }

    private static void record(String row) {
        System.out.println("RF_RESULT " + row + " " + trace);
        trace.clear();
    }

    @SuppressWarnings("deprecation")
    private static void exercise(Player proxy, boolean mapped) {
        assert proxy.getUniqueId().equals(key.getUniqueId()) && proxy.getSessionKey() == key;
        assert proxy.getName().equals("base") && proxy.getDisplayName().equals("base");
        assert proxy.getWorld() == (mapped ? edit : home) && proxy.getLocation() == location;
        assert proxy.getExtent() == proxy.getWorld();
        assert proxy.getGroups()[0].equals(mapped ? "perm" : "base");
        assert proxy.hasPermission("test") == mapped;
        proxy.dispatchCUIEvent(new SelectionShapeEvent("cuboid"));
        proxy.getItemInHand(HandSide.MAIN_HAND);
        proxy.getInventoryBlockBag();
        proxy.getGameMode();
        proxy.sendAnnouncements();
        proxy.floatAt(2, -48, 8, true);
        proxy.printRaw("a");
        proxy.printDebug("b");
        proxy.print("c");
        proxy.printError("d");
        try {
            proxy.getState();
            throw new AssertionError("Players have no entity snapshot");
        } catch (UnsupportedOperationException expected) {
            trace.add(expected.getMessage());
        }
    }

    public static void main(String[] args) {
        var api = WorldEdit.getInstance();
        var manager = api.getPlatformManager();
        var base = player("base");
        var console = (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[]{Actor.class},
            (self, method, params) -> { throw new AssertionError(method); });
        assert manager.createProxyActor(console) == console;
        try {
            manager.createProxyActor(null);
            throw new AssertionError("null");
        } catch (NullPointerException expected) {
            trace.add("null");
        }
        try {
            manager.createProxyActor(base);
            throw new AssertionError("missing platform");
        } catch (NoCapablePlatformException expected) {
            trace.add("absent");
        }
        record("unregistered");

        var providers = List.of(platform(Capability.CONFIGURATION, null), platform(Capability.GAME_HOOKS, null),
            platform(Capability.PERMISSIONS, player("perm")),
            platform(Capability.WORLDEDIT_CUI, player("cui")), platform(Capability.WORLD_EDITING, null));
        providers.forEach(manager::register);
        var listener = new Listener();
        api.getEventBus().register(listener);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            assert listener.calls == 1;
            var first = manager.createProxyActor(base);
            exercise(first, true);
            record("mapped");
            matched = false;
            exercise(manager.createProxyActor(first), true);
            record("nested");
            exercise(manager.createProxyActor(base), false);
            record("fallback");
            for (var step : List.of(Capability.PERMISSIONS, Capability.WORLDEDIT_CUI, Capability.WORLD_EDITING)) {
                failure = step;
                try {
                    manager.createProxyActor(first);
                    throw new AssertionError("failure swallowed");
                } catch (RuntimeException caught) {
                    assert caught == failed;
                }
                record("failure-" + step.name());
            }
            failure = null;
            matched = true;
            exercise(manager.createProxyActor(base), true);
            record("recovery");

            var sessions = api.getSessionManager();
            Request.runWithRequest(() -> {
                var outer = Request.request();
                assert outer.getSession() == null;
                var created = sessions.get(first);
                assert outer.getSession() == created;
                Request.runWithRequest(() -> {
                    assert sessions.get(manager.createProxyActor(first)) == created;
                    assert Request.request().getSession() == null;
                    sessions.remove(first);
                    var next = sessions.get(base);
                    assert next != created && Request.request().getSession() == next;
                });
                assert outer.getSession() == created && sessions.get(first) != created;
            });
            sessions.remove(base);
            trace.clear();
            record("request");
        } finally {
            api.getEventBus().unregister(listener);
            providers.forEach(manager::unregister);
        }
    }
}
