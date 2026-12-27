// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.AbstractPlatform;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.io.WorldEditResourceLoader;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.fluid.FluidCategories;
import com.sk89q.worldedit.world.fluid.FluidCategory;
import com.sk89q.worldedit.world.fluid.FluidType;
import com.sk89q.worldedit.world.fluid.FluidTypes;
import com.sk89q.worldedit.world.registry.Registries;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** Register a configuration provider only. No commands, scheduler or game services. */
public final class PlatformChecks {
    private static final class Provider extends AbstractPlatform {
        private final LocalConfiguration config;

        Provider(Path work) {
            config = new LocalConfiguration() {
                @Override public void load() { throw new AssertionError("Unexpected configuration reload"); }
                @Override public Path getWorkingDirectoryPath() { return work; }
            };
        }

        @Override public LocalConfiguration getConfiguration() { return config; }
        @Override public Map<Capability, Preference> getCapabilities() {
            return Map.of(Capability.CONFIGURATION, Preference.NORMAL);
        }
        @Override public Set<SideEffect> getSupportedSideEffects() { return Set.of(); }
        @Override public String getVersion() { return "1"; }
        @Override public String getPlatformName() { return "Example Host 42"; }
        @Override public String getPlatformVersion() { return "2"; }
        @Override public int getDataVersion() { return 0; }
        @Override public Registries getRegistries() { throw new AssertionError("Unexpected registry query"); }
        @Override public boolean isValidMobType(String type) { return false; }
        @Override public void setGameHooksEnabled(boolean enabled) { throw new AssertionError("Unexpected hooks"); }
        @Override public Player matchPlayer(Player player) { return null; }
        @Override public World matchWorld(World world) { return null; }

        // Only stock javac needs this signature. No Piston classes on the candidate classpath.
        @Override public void registerCommands(org.enginehub.piston.CommandManager manager) {
            throw new AssertionError("Unexpected command registration");
        }
    }

    private static void row(String name, Object... values) {
        System.out.println("RF_RESULT " + name + " " + List.of(values));
    }

    private static String reject(Runnable body) {
        try {
            body.run();
            throw new AssertionError("Expected rejection");
        } catch (IllegalStateException | IllegalArgumentException expected) {
            return expected.getClass().getSimpleName();
        }
    }

    private static void fluids() {
        row("source", FluidTypes.EMPTY.id(), FluidTypes.WATER.id(), FluidTypes.LAVA.id());
        row("flowing", FluidTypes.FLOWING_WATER.id(), FluidTypes.FLOWING_LAVA.id());
        row("aliases", FluidTypes.get("water") == FluidTypes.WATER, FluidTypes.get("missing") == null,
            FluidTypes.get("minecraft:flowing_lava") == FluidTypes.FLOWING_LAVA);
        var custom = new FluidType("test:oil");
        row("custom", FluidTypes.register(custom) == custom, FluidTypes.get("test:oil") == custom,
            FluidType.REGISTRY.get("test:oil") == custom);
        row("invalid", reject(() -> FluidTypes.register(custom)), reject(() -> FluidTypes.get("Water")),
            reject(() -> FluidTypes.register(new FluidType("oil"))));
        row("tags", FluidCategories.LAVA.id(), FluidCategories.WATER.id(),
            FluidCategories.get("lava") == FluidCategories.LAVA,
            FluidCategories.get("minecraft:water") == FluidCategories.WATER);
        var category = new FluidCategory("test:viscous");
        row("register", FluidCategories.register(category) == category,
            FluidCategories.get("test:viscous") == category, FluidCategories.get("missing") == null,
            reject(() -> FluidCategories.register(category)));
        // Stock exposes fluid tag membership as an empty, lazily populated set.
        row("members", FluidCategories.LAVA.getAll().size(), FluidCategories.WATER.contains(FluidTypes.WATER));
    }

    public static void main(String[] args) throws Exception {
        fluids();
        var api = WorldEdit.getInstance();
        var home = Files.createDirectory(Path.of("provider home")).toAbsolutePath();
        var provider = new Provider(home);
        var loader = provider.getResourceLoader();
        row("loader", loader instanceof WorldEditResourceLoader, loader == provider.getResourceLoader(),
            Files.exists(home.resolve(".archive-unpack")));
        row("defaults", provider.getWorlds().size(), provider.getDataFixer() == null, provider.getWatchdog() == null);
        row("scheduler", provider.schedule(1, 3, () -> { throw new AssertionError("Unexpected schedule"); }));
        long before = System.nanoTime() / 50_000_000L;
        long tick = provider.getTickCount();
        row("clock", before <= tick && tick <= System.nanoTime() / 50_000_000L);
        var manager = api.getPlatformManager();
        manager.register(provider);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            row("active", manager.queryCapability(Capability.CONFIGURATION) == provider,
                api.getConfiguration() == provider.getConfiguration());
            row("paths", loader.getLocalResource("lang/test").equals(home.resolve("lang/test")),
                new WorldEditResourceLoader(api).getLocalResource(home.toString()).equals(home));
            var translations = provider.getTranslationManager();
            row("languages", provider.getTranslationManager() == translations, api.getTranslationManager() == translations,
                Files.isDirectory(home.resolve(".archive-unpack")));
            provider.reload();
            row("reload", translations == provider.getTranslationManager(), loader == provider.getResourceLoader());
        } finally {
            manager.unregister(provider);
        }
    }
}
