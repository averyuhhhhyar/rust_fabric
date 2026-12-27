// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.extent.EditSessionEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.extent.AbstractDelegateExtent;
import com.sk89q.worldedit.extent.NullExtent;
import com.sk89q.worldedit.extent.TracingExtent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.lang.reflect.Proxy;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;

public final class TraceChecks {
    private static final BlockVector3 at = BlockVector3.at(-17, 34, 58);
    private static final List<String> messages = new ArrayList<>();

    private TraceChecks() {}

    private static void outcomes() throws Exception {
        var failure = new IllegalArgumentException("fail");
        var sink = new NullExtent() {
            private int attempt;

            @Override public boolean setBiome(BlockVector3 point, BiomeType biome) {
                if (attempt++ == 2) throw failure;
                return attempt == 2;
            }
        };
        var layer = new TracingExtent(sink);
        var seen = layer.getTouchedLocations();
        var rejected = layer.getFailedActions();
        assert !layer.isActive() && seen.isEmpty() && rejected.isEmpty();
        assert !layer.setBiome(at, null);
        assert layer.setBiome(at, null);
        assert !layer.setBlock(at, null) && !layer.setBlock(at, null);
        assert layer.createEntity(new Location(sink, -16.75, 34, 58.5), null) == null;
        assert layer.isActive() && seen.equals(Set.of(at));
        assert rejected.size() == 3 && rejected.get(at).size() == 3;
        System.out.println("RF_RESULT combined " + rejected.get(at));
        var other = at.add(-1, 0, 0);
        try {
            layer.setBiome(other, null);
            throw new AssertionError("exception swallowed");
        } catch (IllegalArgumentException e) {
            assert e == failure;
            assert seen.contains(other) && !rejected.containsKey(other);
        }
        try {
            seen.clear();
            throw new AssertionError("modifiable positions");
        } catch (UnsupportedOperationException expected) {
            assert seen.size() == 2;
        }
        try {
            rejected.get(at).clear();
            throw new AssertionError("modifiable actions");
        } catch (UnsupportedOperationException expected) {
            assert rejected.size() == 3;
        }
        System.out.println("RF_RESULT exceptional " + seen.size() + " " + rejected.size());
    }

    public static final class Listener {
        private final List<EditSession.Stage> stages = new ArrayList<>();

        private int wrapped;
        private int plain;

        @Subscribe
        public void install(EditSessionEvent event) {
            stages.add(event.getStage());
            assert event.getTracingExtents().isEmpty();
            var input = event.getExtent();
            event.setExtent(input);
            assert event.getTracingExtents().isEmpty();
            var outer = new AbstractDelegateExtent(input) {};
            event.setExtent(outer);
            if (input instanceof TracingExtent) {
                assert event.getTracingExtents().size() == 1;
                var wrapper = event.getTracingExtents().getFirst();
                assert event.getExtent() == wrapper && wrapper.getExtent() == outer;
                event.setExtent(wrapper);
                assert event.getTracingExtents().size() == 1;
                wrapped++;
            } else {
                assert event.getExtent() == outer;
                plain++;
            }
        }
    }

    private static Actor actor(LocalSession session) {
        return (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[]{Actor.class},
            (self, method, args) -> switch (method.getName()) {
                case "sendAnnouncements" -> {
                    messages.add("version");
                    session.tellVersion((Actor) self);
                    yield null;
                }
                case "isPlayer" -> false;
                case "hasPermission" -> true;
                case "printDebug", "printError" -> {
                    var message = (TranslatableComponent) args[0];
                    var parts = message.args().stream().map(value -> ((TextComponent) value).content()).toList();
                    messages.add(method.getName() + " " + message.key() + " " + parts);
                    yield null;
                }
                default -> throw new AssertionError(method);
            });
    }

    private static void sessions(WorldEdit api, Listener listener) throws Exception {
        var local = new LocalSession();
        var actor = actor(local);
        local.tellVersion(actor);
        local.tellVersion(actor);
        assert messages.equals(List.of("version"));
        var broken = new LocalSession();
        var failure = new IllegalStateException("announce");
        Actor throwing = (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[]{Actor.class},
            (self, method, arguments) -> { throw failure; });
        try {
            broken.tellVersion(throwing);
            throw new AssertionError("lost announcement failure");
        } catch (IllegalStateException expected) {
            assert expected == failure;
        }
        broken.tellVersion(actor);
        assert messages.size() == 1;
        System.out.println("RF_RESULT announce " + messages);
        messages.clear();
        var world = new NullWorld() {};
        var builder = api.newEditSessionBuilder().world(world);
        assert !builder.isTracing() && builder.tracing(true) == builder && builder.isTracing();
        try {
            builder.build();
            throw new AssertionError("tracing requires an actor");
        } catch (NullPointerException expected) {
            System.out.println("RF_RESULT missing " + expected.getMessage());
        }
        try (var empty = builder.actor(actor).build()) {
            assert empty.getWorld() == world;
        }
        assert messages.size() == 1 && messages.getFirst().contains("worldedit.trace.no-tracing-extents");
        System.out.println("RF_RESULT empty " + messages);
        messages.clear();
        assert listener.stages.equals(List.of(EditSession.Stage.BEFORE_CHANGE,
            EditSession.Stage.BEFORE_REORDER, EditSession.Stage.BEFORE_HISTORY));
        System.out.println("RF_RESULT stages " + listener.stages);

        local.setWorldOverride(world);
        local.setMask(point -> false);
        assert !local.isTracingActions();
        local.setTracingActions(true);
        assert local.isTracingActions();
        var stone = new BlockType("minecraft:stone").getDefaultState();
        try (var edit = local.createEditSession(actor)) {
            assert !edit.setBlock(at, stone);
            assert !edit.setBlock(at, stone);
            assert !edit.setBiome(at, null);
            assert messages.isEmpty();
        }
        assert messages.size() == 1 && messages.getFirst().contains("extent.MaskingExtent");
        System.out.println("RF_RESULT masked " + messages);
        messages.clear();
        local.setTracingActions(false);
        try (var edit = local.createEditSession(actor)) {
            assert !edit.setBlock(at, stone);
        }
        assert messages.isEmpty();
        assert listener.wrapped == 6 && listener.plain == 3 : listener.stages;
        System.out.println("RF_RESULT disabled " + listener.stages.size());
    }

    private static final class Messages {
        static Object load() throws java.io.IOException {
            var path = Path.of("translations");
            return new TranslationManager(new ArchiveUnpacker(path.resolve("archives")), path::resolve);
        }
    }

    public static void main(String[] args) throws Exception {
        outcomes();
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:trace";
                case "getConfiguration" -> config;
                case "getTranslationManager" -> Messages.load();
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.GAME_HOOKS, Preference.NORMAL);
                case "getRegistries" -> BundledRegistries.getInstance();
                case "getWatchdog", "setGameHooksEnabled" -> null;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        BlockType.REGISTRY.register("minecraft:air", new BlockType("minecraft:air"));
        var api = WorldEdit.getInstance();
        var listener = new Listener();
        api.getPlatformManager().register(platform);
        api.getEventBus().register(listener);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            sessions(api, listener);
        } finally {
            api.getEventBus().unregister(listener);
            api.getPlatformManager().unregister(platform);
        }
    }
}
