// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformReadyEvent;
import com.sk89q.worldedit.event.platform.PlatformUnreadyEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.lifecycle.ConstantLifecycled;
import com.sk89q.worldedit.util.lifecycle.SimpleLifecycled;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.BlockRegistry;
import com.sk89q.worldedit.world.registry.Registries;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.OptionalInt;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

/** Run the release-compiled caller under -ea. The races argument adds implementation-specific regressions. */
public final class LifecycleChecks {
    private static final List<String> trace = new ArrayList<>();
    private static Runnable beforeId = () -> {};

    private LifecycleChecks() {}

    private static void record(String label) {
        System.out.println("RF_RESULT " + label + " " + trace);
        trace.clear();
    }

    private static void values() {
        var source = SimpleLifecycled.<Integer>invalid();
        var count = new AtomicInteger();
        var mapped = source.map(n -> {
            count.incrementAndGet();
            return n * 3;
        });
        var filtered = source.filter(n -> n % 2 == 0);
        var branch = source.flatMap(n -> new ConstantLifecycled<>("id-" + n));
        source.events().onInvalidated(trace, (log, value) -> log.add("invalid"));
        source.events().onNewValue(trace, (log, value) -> log.add("new-" + value.valueOrThrow()));
        assert !mapped.isValid() && !branch.isValid();
        source.newValue(1);
        assert mapped.isValid() && count.get() == 0;
        assert mapped.valueOrThrow() == 3 && mapped.valueOrThrow() == 3 && count.get() == 1;
        assert filtered.value().isEmpty() && branch.valueOrThrow().equals("id-1");
        source.newValue(2);
        assert mapped.valueOrThrow() == 6 && count.get() == 2;
        assert filtered.valueOrThrow() == 2 && branch.valueOrThrow().equals("id-2");
        source.newValue(2);
        assert mapped.valueOrThrow() == 6 && count.get() == 3;
        source.invalidate();
        source.invalidate();
        assert !mapped.isValid() && !filtered.isValid() && !branch.isValid();
        try {
            mapped.valueOrThrow();
            throw new AssertionError("invalid map");
        } catch (IllegalStateException expected) {
            trace.add(expected.getMessage());
        }
        record("values");
    }

    private static Platform provider(String name, Preference offer) {
        var blocks = (BlockRegistry) Proxy.newProxyInstance(BlockRegistry.class.getClassLoader(),
            new Class<?>[]{BlockRegistry.class}, (self, method, args) -> {
                if (!method.getName().equals("getInternalBlockStateId")) throw new AssertionError(method);
                beforeId.run();
                return OptionalInt.of(17);
            });
        var registries = (Registries) Proxy.newProxyInstance(Registries.class.getClassLoader(),
            new Class<?>[]{Registries.class}, (self, method, args) -> {
                if (!method.getName().equals("getBlockRegistry")) throw new AssertionError(method);
                return blocks;
            });
        return (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, args) -> switch (method.getName()) {
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == args[0];
                case "toString", "getPlatformName", "id" -> name;
                case "getVersion", "getPlatformVersion" -> "1";
                case "getRegistries" -> registries;
                case "getCapabilities" -> Map.of(Capability.GAME_HOOKS, offer, Capability.WORLD_EDITING, offer);
                case "setGameHooksEnabled" -> {
                    trace.add(name + "-" + args[0]);
                    yield null;
                }
                default -> throw new AssertionError(method);
            });
    }

    private static void noWorker() {
        try {
            WorldEdit.getInstance().getPlatformManager().getExecutorService();
            throw new AssertionError("No active platform");
        } catch (IllegalStateException expected) {
            trace.add("inactive");
        }
    }

    private static void platforms(boolean races) throws Exception {
        var api = WorldEdit.getInstance();
        var manager = api.getPlatformManager();
        var bus = api.getEventBus();
        var primary = provider("primary", Preference.PREFERRED);
        var fallback = provider("fallback", Preference.NORMAL);
        var hooks = manager.getPreferred(Capability.GAME_HOOKS);
        assert !hooks.isValid();
        hooks.events().onInvalidated(trace, (log, value) -> log.add("lost"));
        hooks.events().onNewValue(trace, (log, value) -> log.add("prefer-" + value.valueOrThrow().id()));
        noWorker();
        manager.register(fallback);
        bus.post(new PlatformsRegisteredEvent());
        assert manager.getPreferred(Capability.GAME_HOOKS) == hooks && hooks.valueOrThrow() == fallback;
        manager.register(primary);
        bus.post(new PlatformsRegisteredEvent());
        bus.post(new PlatformsRegisteredEvent());
        assert hooks.valueOrThrow() == primary && manager.queryCapability(Capability.GAME_HOOKS) == primary;
        record("preference");

        var type = new BlockType("test:single") {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return Map.of(); }
        };
        BlockType.REGISTRY.register(type.id(), type);
        var started = new CountDownLatch(1);
        var release = new CountDownLatch(1);
        var stopped = new CountDownLatch(1);
        bus.post(new PlatformReadyEvent(primary));
        var executor = manager.getExecutorService();
        try {
            assert BlockStateIdAccess.getBlockStateById(17) == type.getDefaultState();
            assert executor.submit(() -> Thread.currentThread().getName()).get(5, TimeUnit.SECONDS)
                .startsWith("WorldEdit Task Executor - ");
            bus.post(new PlatformReadyEvent(fallback));
            assert manager.getExecutorService() == executor;
            executor.execute(() -> {
                started.countDown();
                try {
                    release.await();
                } catch (InterruptedException expected) {
                    stopped.countDown();
                }
            });
            assert started.await(5, TimeUnit.SECONDS);
            var waiting = executor.submit(() -> 17);
            for (int i = 1; i < 20; i++) executor.execute(() -> {});
            try {
                executor.execute(() -> {});
                throw new AssertionError("queue exceeded bound");
            } catch (RejectedExecutionException expected) {
                trace.add("bounded");
            }
            bus.post(new PlatformUnreadyEvent(fallback));
            assert manager.getExecutorService() == executor && !executor.isShutdown();
            bus.post(new PlatformUnreadyEvent(primary));
            assert executor.isShutdown() && stopped.await(5, TimeUnit.SECONDS);
            assert executor.awaitTermination(5, TimeUnit.SECONDS);
            if (races) assert waiting.isCancelled();
            noWorker();
            assert BlockStateIdAccess.getBlockStateById(17) == null;
            bus.post(new PlatformReadyEvent(primary));
            assert manager.getExecutorService() != executor;
            bus.post(new PlatformUnreadyEvent(primary));
            record("ready");
        } finally {
            release.countDown();
            executor.shutdownNow();
        }

        assert manager.unregister(primary) && hooks.valueOrThrow() == fallback;
        assert manager.unregister(fallback) && !hooks.isValid();
        record("fallback");
        if (races) {
            manager.register(primary);
            manager.handlePlatformsRegistered(new PlatformsRegisteredEvent());
            beforeId = () -> manager.unregister(primary);
            manager.handleNewPlatformReady(new PlatformReadyEvent(primary));
            beforeId = () -> {};
            noWorker();
            assert !hooks.isValid() && manager.getPlatforms().isEmpty();
            assert BlockStateIdAccess.getBlockStateById(17) == null;
            manager.register(primary);
            manager.handlePlatformsRegistered(new PlatformsRegisteredEvent());
            var fault = new IllegalArgumentException("observer");
            hooks.events().onInvalidated(fault, (owner, value) -> { throw owner; });
            try {
                manager.unregister(primary);
                throw new AssertionError("Lost callback failure");
            } catch (IllegalArgumentException expected) {
                assert expected == fault;
            }
            assert !hooks.isValid() && !manager.getPreferred(Capability.WORLD_EDITING).isValid();
        }
    }

    private static void nestedReloads() {
        var upstream = SimpleLifecycled.<Integer>invalid();
        var switched = upstream.flatMap(n -> {
            if (n == 1) upstream.newValue(2);
            return new ConstantLifecycled<>(n);
        });
        upstream.newValue(1);
        assert switched.valueOrThrow() == 2 : "superseded branch";

        var changes = SimpleLifecycled.<Integer>invalid();
        var matching = changes.filter(n -> {
            if (n == 1) changes.newValue(2);
            return n == 1;
        });
        changes.newValue(1);
        assert !matching.isValid() : "stale predicate";

        var value = SimpleLifecycled.valid(1);
        var derived = value.map(n -> n * 10);
        assert derived.valueOrThrow() == 10;
        value.events().onInvalidated(value, (target, old) -> target.newValue(3));
        value.newValue(2);
        assert value.valueOrThrow() == 3 && derived.valueOrThrow() == 30 : "lost nested reload";

        var queried = SimpleLifecycled.valid(1);
        var faulty = queried.map(n -> {
            if (n == 1) queried.newValue(2);
            return n;
        });
        try {
            faulty.value();
            throw new AssertionError("unstable mapper");
        } catch (IllegalStateException expected) {
            assert faulty.valueOrThrow() == 2;
        }
        System.out.println("RF_NESTED superseded branches, filters, lazy mapping and cache invalidation OK");
    }

    private static void races() throws Exception {
        var a = SimpleLifecycled.valid(1);
        var b = SimpleLifecycled.valid(2);
        var switcher = SimpleLifecycled.valid(true);
        var view = switcher.flatMap(first -> first ? a : b);
        switcher.newValue(false);
        a.newValue(3);
        assert view.valueOrThrow() == 2;
        switcher.newValue(true);
        b.invalidate();
        assert view.valueOrThrow() == 3;
        a.newValue(4);
        assert view.valueOrThrow() == 4;

        var source = SimpleLifecycled.<String>invalid();
        var first = new CountDownLatch(1);
        var second = new CountDownLatch(1);
        var late = new AtomicInteger();
        source.events().onNewValue(first, (entered, value) -> {
            entered.countDown();
            try {
                if (!second.await(5, TimeUnit.SECONDS)) throw new AssertionError("callback held the registry lock");
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        });
        var listener = Thread.ofPlatform().start(() -> {
            try {
                if (!first.await(5, TimeUnit.SECONDS)) throw new AssertionError("missing registration");
                source.events().onNewValue(late, (count, value) -> {
                    count.incrementAndGet();
                    second.countDown();
                });
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        });
        source.newValue("ready");
        listener.join(5000);
        assert !listener.isAlive() && late.get() == 1;
        source.newValue("again");
        assert late.get() == 2;
        System.out.println("RF_LIFETIME replacements, callback reentry and shutdown OK");
    }

    public static void main(String[] args) throws Exception {
        if (args.length == 1 && args[0].equals("nested")) {
            nestedReloads();
            return;
        }
        boolean extra = args.length == 1 && args[0].equals("races");
        values();
        platforms(extra);
        if (extra) races();
    }
}
