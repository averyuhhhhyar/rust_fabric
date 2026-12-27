package dev.rustfabric.worldedit.replay;

import com.google.gson.JsonParser;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcConfiguration;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import com.sk89q.worldedit.session.PlacementType;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.session.SessionManager;
import com.sk89q.worldedit.session.SessionOwner;
import com.sk89q.worldedit.util.PropertiesConfiguration;
import com.sk89q.worldedit.util.asset.ImageHeightmapLoader;
import com.sk89q.worldedit.util.asset.holder.ImageHeightmap;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.io.file.FilenameException;
import com.sk89q.worldedit.util.io.file.FilenameResolutionException;
import com.sk89q.worldedit.util.translation.TranslationManager;
import dev.rustfabric.worldedit.AssetColors;
import dev.rustfabric.worldedit.HeightSampler;
import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.IntSupplier;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;
import javax.imageio.ImageIO;

/** Run with -ea. Every platform callback here is synchronous on the owner thread. */
public final class SessionChecks {
    private SessionChecks() {}

    private static final class Key implements SessionKey {
        private final UUID id;
        private final Thread owner = Thread.currentThread();
        private Runnable beforeCheck = () -> {};
        private Runnable beforeName = () -> {};
        private Runnable beforeSave = () -> {};
        private boolean active = true;
        private boolean persistent;

        Key(int number) { id = new UUID(0, number); }
        public UUID getUniqueId() { return id; }
        public String getName() {
            beforeName.run();
            return "user-" + id.getLeastSignificantBits();
        }
        public boolean isPersistent() {
            if (Thread.currentThread() != owner) throw new AssertionError("background persistence check");
            beforeSave.run();
            return persistent;
        }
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

    private static void persistence(SessionManager sessions, Path home) throws IOException {
        var directory = home.resolve("sessions");
        var key = new Key(4);
        var owner = actor(key, new ArrayList<>(), new boolean[]{true});
        var file = directory.resolve(key.getUniqueId() + ".json");
        sessions.get(owner).setLastScript("transient");
        sessions.clear();
        assert !Files.exists(file);

        key.persistent = true;
        var active = sessions.get(owner);
        active.setDefaultRegionSelector(RegionSelectorType.SPHERE);
        active.setLastScript("first");
        active.setTimeout(222);
        active.setCUISupport(true);
        active.setCUIVersion(9);
        sessions.maintain();
        active.setLastScript("last");
        sessions.unload();
        var saved = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
        assert saved.keySet().equals(java.util.Set.of("defaultSelector", "lastScript")) : saved;
        assert "last".equals(saved.get("lastScript").getAsString());
        var restored = sessions.get(owner);
        assert restored.getDefaultRegionSelector() == RegionSelectorType.SPHERE;
        assert "last".equals(restored.getLastScript()) && !restored.isDirty();
        assert !restored.hasCUISupport() && restored.getTimeout() != 222;
        sessions.clear();

        String legacy = """
            {"defaultSelector":"UNKNOWN","wandItem":"missing:wand","wandItemDefault":false,
             "navWandItemDefault":null,"extension":{"list":[null,true,9007199254740993]}}
            """;
        Files.writeString(file, legacy);
        var old = sessions.get(owner);
        assert old.getDefaultRegionSelector() == null;
        old.setUseServerCUI(true);
        sessions.clear();
        var expected = JsonParser.parseString(legacy).getAsJsonObject();
        expected.addProperty("useServerCUI", true);
        assert JsonParser.parseString(Files.readString(file)).equals(expected);

        // An external edit after the initial load takes precedence.
        sessions.get(owner).setLastScript("stale");
        Files.writeString(file, legacy);
        sessions.clear();
        assert legacy.equals(Files.readString(file));
        for (String bad : List.of("null", "{", "{\"x\":1,\"x\":2}")) {
            Files.writeString(file, bad);
            sessions.get(owner).setLastScript("discard");
            sessions.clear();
            assert bad.equals(Files.readString(file));
        }
        Files.delete(file);
        Files.delete(directory);
        System.out.println("RF_SESSION detached saves, owner reload, foreign data and invalid files OK");
    }

    private static void reentrant(SessionManager sessions, Path home) throws IOException {
        var failures = new ArrayList<String>();
        var queries = new ArrayList<String>();
        boolean[] bypass = {true};
        var key = new Key(5);
        var owner = actor(key, queries, bypass);
        var replacement = actor(new Key(5), queries, bypass);
        var first = sessions.get(owner);
        key.beforeName = () -> {
            sessions.remove(owner);
            assert sessions.get(replacement) != first;
        };
        if (sessions.findByName("user-5") == first) failures.add("stale name lookup");
        assert sessions.findByName("user-5") == sessions.getIfPresent(replacement);
        sessions.clear();

        var transientOwner = actor(new Key(6), queries, bypass);
        key.persistent = true;
        var previous = sessions.get(owner);
        previous.setUseServerCUI(true);
        key.beforeSave = () -> {
            sessions.remove(owner);
            assert sessions.get(replacement) != previous;
            sessions.get(transientOwner);
        };
        sessions.unload();
        if (sessions.contains(owner) || sessions.contains(transientOwner)) failures.add("survived unload");
        sessions.clear();
        var directory = home.resolve("sessions");
        assert !Files.exists(directory.resolve(key.id + ".json"));

        // Trigger unload from the second callback, independent of map order.
        // The first dirty snapshot must be durable before unload returns.
        var left = new Key(7);
        var right = new Key(8);
        left.persistent = right.persistent = true;
        var leftFile = directory.resolve(left.id + ".json");
        var rightFile = directory.resolve(right.id + ".json");
        var leftSession = sessions.get(actor(left, queries, bypass));
        var rightSession = sessions.get(actor(right, queries, bypass));
        leftSession.setUseServerCUI(true);
        rightSession.setUseServerCUI(true);
        int[] calls = {0};
        left.beforeSave = right.beforeSave = () -> {
            if (++calls[0] == 2) {
                sessions.unload();
                if (!Files.exists(leftFile) || !Files.exists(rightFile)) failures.add("post-unload write");
            }
        };
        sessions.maintain();
        assert calls[0] >= 2;
        sessions.clear();
        for (var file : List.of(leftFile, rightFile)) {
            assert JsonParser.parseString(Files.readString(file)).getAsJsonObject().get("useServerCUI").getAsBoolean();
            Files.delete(file);
        }
        Files.delete(directory);
        assert failures.isEmpty() : failures;
    }

    private static void rejected(WorldEdit api, Path root, String name) throws FilenameException {
        try {
            throw new AssertionError(api.getSafeSaveFile(null, root.toFile(), name, "txt"));
        } catch (FilenameResolutionException denied) {
            assert denied.getFilename().equals(name);
        }
    }

    private static void fileLinks(WorldEdit api, Path home) throws IOException, FilenameException {
        if (!home.getFileSystem().supportedFileAttributeViews().contains("posix")) return;
        Path root = Files.createDirectory(home.resolve("selected"));
        Path target = Files.createDirectory(root.resolve("contents"));
        Path inside = Files.createSymbolicLink(root.resolve("inside"), Path.of("contents"));
        Path outside = Files.createSymbolicLink(root.resolve("outside"), Path.of(".."));
        Path leaf = Files.createSymbolicLink(root.resolve("leaf.txt"), Path.of("..", "other.txt"));
        Path other = Files.createFile(home.resolve("other.txt"));
        var config = api.getConfiguration();
        assert !config.allowSymlinks;
        try {
            rejected(api, root, "inside/fresh");
            rejected(api, root, "outside/fresh");
            rejected(api, root, "leaf.txt");
            config.allowSymlinks = true;
            assert api.getSafeOpenFile(null, root.toFile(), "inside/fresh", "txt").toPath()
                .equals(inside.toAbsolutePath().normalize().resolve("fresh.txt"));
            rejected(api, root, "outside/fresh");
            rejected(api, root, "leaf.txt");
            Files.delete(other);
            rejected(api, root, "leaf.txt");
        } finally {
            config.allowSymlinks = false;
            for (Path path : List.of(leaf, outside, inside, other, target, root)) Files.deleteIfExists(path);
        }
    }

    private static byte[] png(int width, int height) throws IOException {
        var image = new BufferedImage(width, height, BufferedImage.TYPE_INT_RGB);
        image.setRGB(0, 0, 0xff55aacc);
        var output = new ByteArrayOutputStream();
        if (!ImageIO.write(image, "png", output)) throw new AssertionError("PNG encoder unavailable");
        return output.toByteArray();
    }

    private static void brushSamples() throws IOException {
        var source = new BufferedImage(2, 2, BufferedImage.TYPE_INT_ARGB);
        source.setRGB(0, 0, 2, 2, new int[]{0xff00ff03, 0x80332523, 0x00ff0000, 0xffffffff}, 0, 2);
        var buffer = new ByteArrayOutputStream();
        assert ImageIO.write(source, "png", buffer);
        byte[] data = buffer.toByteArray();
        for (int n = 1; n <= 65; n += 2) {
            var reference = new BufferedImage(n, n, BufferedImage.TYPE_INT_RGB);
            var graphics = reference.createGraphics();
            try {
                graphics.drawImage(source, 0, 0, n, n, null);
            } finally {
                graphics.dispose();
            }
            int[] grid = new int[n * n];
            assert HeightSampler.pixels(data, n, grid) && AssetColors.orient(grid, n);
            for (int x = 0; x < n; x++) {
                for (int z = 0; z < n; z++) {
                    int pixel = reference.getRGB(x, n - z - 1);
                    assert grid[x * n + z] == ((pixel >>> 16) & 255) + ((pixel >>> 8) & 255) + (pixel & 255);
                }
            }
        }
        assert !HeightSampler.pixels(data, 2, new int[4]);
        assert !HeightSampler.pixels(data, 67, new int[67 * 67]);
        assert !HeightSampler.pixels(data, 3, new int[8]);
        assert !HeightSampler.pixels(new byte[]{1}, 1, new int[1]);
    }

    private static void assetLimits(WorldEdit api, Path home) throws IOException {
        var root = home.resolve("assets");
        assert !Files.exists(root);
        var assets = api.getAssetLoaders();
        assert Files.isDirectory(root);
        var loader = new ImageHeightmapLoader(api, root);
        var file = root.resolve("map.png");
        var sibling = home.resolve("sibling.png");
        var link = root.resolve("link.png");
        try {
            byte[] valid = png(1, 1);
            for (var data : List.of(png(1025, 1), png(513, 512), new byte[]{1, 2, 3},
                    java.util.Arrays.copyOf(valid, (1 << 20) + 1))) {
                Files.write(file, data);
                assert loader.getAsset("map.png") == null;
            }
            Files.write(file, valid);
            var loaded = loader.getAsset("map.png");
            assert loaded != null;
            assert loaded.getHeightAt(0, 0, 1) == (85 + 170 + 204) / 3D / 255D;
            try {
                throw new AssertionError(loaded.getHeightAt(0, 0, 513));
            } catch (IllegalArgumentException expected) {
                assert loaded.getHeightAt(0, 0, 1) > 0;
            }
            Files.write(sibling, valid);
            assert loader.getAsset("../sibling.png") == null;
            assert assets.getAssetLoader(ImageHeightmap.class, "../sibling.png").isEmpty();
            if (home.getFileSystem().supportedFileAttributeViews().contains("posix")) {
                Files.createSymbolicLink(link, Path.of("..", "sibling.png"));
                assert loader.getAsset("link.png") == null;
                assert assets.getAssetLoader(ImageHeightmap.class, "link.png").isEmpty();
                assert assets.getFilesForAsset(ImageHeightmap.class).equals(List.of(file));
            }
        } finally {
            for (var path : List.of(link, file, sibling, root)) Files.deleteIfExists(path);
        }
    }

    private static void schematicLimits(WorldEdit api, Path home, AtomicReference<Runnable> callback)
            throws IOException {
        var config = api.getConfiguration();
        var prior = config.saveDir;
        config.saveDir = "./本/Lab 1/";
        var index = api.getSchematicsManager();
        var root = home.resolve("本/Lab 1");
        assert index.getRoot().equals(root.toRealPath());
        var good = Files.createFile(root.resolve("One.schem"));
        var hidden = Files.createFile(root.resolve(".tmp.schem"));
        var invalid = Files.createFile(root.resolve("📁.schem"));
        var link = root.resolve("loop");
        var alias = home.resolve("alias");
        boolean posix = home.getFileSystem().supportedFileAttributeViews().contains("posix");
        if (posix) {
            Files.createSymbolicLink(link, Path.of("."));
            Files.createSymbolicLink(alias, Path.of("本"));
        }
        try {
            assert index.getSchematicPaths().equals(java.util.Set.of(good));
            var deep = root;
            for (int i = 0; i < 33; i++) deep = Files.createDirectory(deep.resolve("dir"));
            index.update();
            assert index.getSchematicPaths().isEmpty(); // No partial snapshot on overflow.
            while (!deep.equals(root)) {
                Files.delete(deep);
                deep = deep.getParent();
            }
            index.update();
            assert index.getSchematicPaths().equals(java.util.Set.of(good));
            var names = new ArrayList<>(List.of("", ".hidden", "../escape", "new/../escape",
                home.toString(), "bad\\name", "\ud800"));
            if (posix) names.add("alias/nested");
            for (String name : names) {
                config.saveDir = name;
                try {
                    index.init();
                    throw new AssertionError("Accepted a malformed save directory");
                } catch (IllegalArgumentException expected) {
                    assert !Files.exists(home.resolve("new")) && !Files.exists(home.resolve("本/nested"));
                }
            }
            config.saveDir = "retired";
            callback.set(() -> {
                var close = new Thread(index::uninit);
                close.start();
                try {
                    close.join(3000);
                    assert !close.isAlive();
                } catch (InterruptedException failure) {
                    Thread.currentThread().interrupt();
                    throw new AssertionError(failure);
                }
            });
            index.init();
            assert callback.get() == null && !Files.exists(home.resolve("retired"));
            try {
                throw new AssertionError(index.getSchematicPaths());
            } catch (NullPointerException expected) {
                assert index.getRoot().equals(root);
            }
        } finally {
            config.saveDir = prior;
            index.uninit();
            for (var path : List.of(alias, link, good, hidden, invalid, root, root.getParent())) Files.deleteIfExists(path);
        }
    }

    private static void configurationLimits(Path home) throws IOException, ReflectiveOperationException {
        int history = LocalSession.MAX_HISTORY_SIZE;
        Path parent = Files.createDirectory(home.resolve("configuration"));
        Path target = parent.resolve("worldedit.properties");
        Path file = Files.createTempFile(Path.of("."), "parentless-", ".properties").getFileName();
        try {
            var standalone = new PropertiesConfiguration(file);
            standalone.load();
            assert Files.size(file) > 0;
            var core = new CoreMcConfiguration(parent);
            Files.writeString(target, "profile=true\nmax-radius=17\ncheat-mode=1\nuse-in-creative=true\n");
            core.load();
            assert core.profile && core.maxRadius == 17 && core.creativeEnable && core.cheatMode;
            var constructor = CoreMcConfiguration.class.getDeclaredConstructor(Path.class, boolean.class);
            constructor.setAccessible(true);
            var managed = constructor.newInstance(parent, true);
            String before = Files.readString(target);
            try {
                managed.load();
                throw new AssertionError("Detached live configuration loaded a standalone file");
            } catch (IllegalStateException expected) {
                assert !managed.profile && !managed.cheatMode && Files.readString(target).equals(before);
            }
            String invalid = "profile=false\nmax-radius=1\nbad=\\uFFFF\\uQQQQ\n";
            Files.writeString(target, invalid);
            try {
                core.load();
                throw new AssertionError("Malformed configuration accepted");
            } catch (IllegalArgumentException expected) {
                assert Files.readString(target).equals(invalid);
            }
            Files.writeString(target, "log-file=other\n");
            core.load();
            assert core.profile && core.maxRadius == 17 && core.logFile.equals("other");
            Files.write(target, new byte[(1 << 20) + 1]);
            core.load();
            assert Files.size(target) == (1 << 20) + 1 && core.maxRadius == 17;
            if (home.getFileSystem().supportedFileAttributeViews().contains("posix")) {
                Files.delete(target);
                Files.createSymbolicLink(target, file.toAbsolutePath());
                try {
                    core.load();
                    throw new AssertionError("Linked configuration accepted");
                } catch (IllegalArgumentException expected) {
                    assert Files.isSymbolicLink(target) && core.maxRadius == 17;
                }
            }
        } finally {
            LocalSession.MAX_HISTORY_SIZE = history;
            for (Path entry : List.of(target, file, parent)) Files.deleteIfExists(entry);
        }
    }

    private static void archives(ArchiveUnpacker unpacker, Path home) throws IOException {
        var file = home.resolve("bad.zip");
        for (String name : List.of("../outside", "/root", "a\\b", ".unpack_finished", "large")) {
            try (var out = new ZipOutputStream(Files.newOutputStream(file))) {
                out.putNextEntry(new ZipEntry(name));
                if (name.equals("large")) out.write(new byte[(2 << 20) + 1]);
            }
            try {
                throw new AssertionError(unpacker.unpackArchive(file.toUri().toURL()));
            } catch (IOException expected) {
                assert !Files.exists(home.resolve("outside"));
            }
        }
        Files.delete(file);
        // Rejections must leave no published directory or staging file.
        try (var children = Files.list(home.resolve("archives"))) {
            assert children.findAny().isEmpty();
        }
    }

    public static void main(String[] args) throws IOException, FilenameException, ReflectiveOperationException {
        var home = Files.createTempDirectory(Path.of(".").toAbsolutePath().normalize(), "session-check-");
        var callback = new AtomicReference<Runnable>();
        var config = new LocalConfiguration() {
            @Override public Path getWorkingDirectoryPath() {
                var action = callback.getAndSet(null);
                if (action != null) action.run();
                return home;
            }
            @Override public void load() { throw new AssertionError("unexpected reload"); }
        };
        var unpacker = new ArchiveUnpacker(home.resolve("archives"));
        archives(unpacker, home);
        var messages = new TranslationManager(unpacker, home::resolve);
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion" -> "1";
                case "getConfiguration" -> config;
                case "getTranslationManager" -> messages;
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
            reentrant(edit.getSessionManager(), home);
            persistence(edit.getSessionManager(), home);
            fileLinks(edit, home);
            assetLimits(edit, home);
            brushSamples();
            schematicLimits(edit, home, callback);
            configurationLimits(home);
        } finally {
            edit.getSessionManager().unload();
            manager.unregister(platform);
            Files.delete(home.resolve("archives"));
            Files.delete(home);
        }
    }
}
