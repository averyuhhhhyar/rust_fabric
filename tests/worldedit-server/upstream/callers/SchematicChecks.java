// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.ConfigurationLoadEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.internal.schematic.SchematicsManager;
import com.sk89q.worldedit.internal.schematic.backends.PollingSchematicsBackend;
import com.sk89q.worldedit.internal.schematic.backends.SchematicsBackend;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;

public final class SchematicChecks {
    private static void record(String name, Object value) {
        System.out.println("RF_RESULT " + name + " " + value);
    }

    private static List<String> names(Path root, Set<Path> files) {
        return files.stream().map(path -> root.relativize(path).toString().replace('\\', '/')).sorted().toList();
    }

    // The reference starts its filesystem watcher asynchronously.
    private static List<String> await(SchematicsManager index, String... expected) throws InterruptedException {
        long start = System.nanoTime();
        do {
            var paths = names(index.getRoot(), index.getSchematicPaths());
            if (paths.equals(List.of(expected))) return paths;
            Thread.sleep(10);
        } while (System.nanoTime() - start < 3_000_000_000L);
        throw new AssertionError(index.getSchematicPaths());
    }

    private static String rejected(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("Unexpected success");
        } catch (NullPointerException | UnsupportedOperationException expected) {
            return expected.getClass().getSimpleName();
        }
    }

    public static void main(String[] args) throws Exception {
        var home = Files.createDirectory(Path.of("survey 😺")).toAbsolutePath().normalize();
        var config = new LocalConfiguration() {
            @Override public Path getWorkingDirectoryPath() { return home; }
            @Override public void load() {}
        };
        config.saveDir = "archive maps";
        var root = Files.createDirectory(home.resolve(config.saveDir));
        Files.writeString(root.resolve("House.COPY.schem"), "one");
        Files.writeString(root.resolve("note.txt"), "metadata");
        var api = WorldEdit.getInstance();
        var index = api.getSchematicsManager();
        record("initial", List.of(rejected(index::getRoot), rejected(index::getSchematicPaths), rejected(index::update)));
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:paths";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL);
                case "getConfiguration" -> config;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            assert api.getSchematicsManager() == index && index.getRoot().equals(root.toRealPath());
            record("root", index.getRoot().getFileName());
            record("first", await(index, "House.COPY.schem", "note.txt"));
            var fixed = index.getSchematicPaths();
            record("immutable", rejected(fixed::clear));
            SchematicsBackend poll = PollingSchematicsBackend.create(root);
            poll.init();
            try {
                record("polled", names(root, poll.getPaths()));
                Files.delete(root.resolve("note.txt"));
                Files.writeString(root.resolve("Workshop 2.schematic"), "two");
                record("cached", names(root, poll.getPaths()));
                poll.update();
                record("refresh", names(root, poll.getPaths()));
            } finally {
                poll.uninit();
            }
            index.update();
            record("live", await(index, "House.COPY.schem", "Workshop 2.schematic"));
            assert names(root, fixed).equals(List.of("House.COPY.schem", "note.txt"));
            config.saveDir = "新しい/second";
            var nested = Files.createDirectories(home.resolve(config.saveDir).resolve("rooms"));
            Files.writeString(nested.resolve("room.schem"), "three");
            api.getEventBus().post(new ConfigurationLoadEvent(config));
            record("reload", index.getRoot().equals(nested.getParent().toRealPath()));
            record("nested", await(index, "rooms/room.schem"));
        } finally {
            api.getPlatformManager().unregister(platform);
            index.uninit();
        }
        record("closed", List.of(rejected(index::getSchematicPaths), rejected(index::update)));
        record("prior", index.getRoot().getFileName());
    }
}
