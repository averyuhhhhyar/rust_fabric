// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.util.asset.AssetLoadTask;
import com.sk89q.worldedit.util.asset.AssetLoader;
import com.sk89q.worldedit.util.asset.AssetLoaders;
import com.sk89q.worldedit.util.asset.ImageHeightmapLoader;
import com.sk89q.worldedit.util.asset.holder.ImageHeightmap;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import javax.imageio.ImageIO;

/** Local files only. Use decoded pixels, never the machine's image file paths, in comparisons. */
public final class AssetChecks {
    private static void record(String label, Object result) {
        System.out.println("RF_RESULT " + label + " " + result);
    }

    private static BufferedImage pixels() {
        var image = new BufferedImage(3, 2, BufferedImage.TYPE_INT_ARGB);
        image.setRGB(0, 0, 3, 2, new int[]{
            0xff010203, 0xffa50433, 0xffffffff,
            0xff000000, 0x807ec9fa, 0x00ffffff
        }, 0, 3);
        return image;
    }

    private static List<Long> samples(ImageHeightmap heights, int size) {
        var values = new ArrayList<Long>();
        for (int x = 0; x < size; x++) {
            for (int z = 0; z < size; z++) {
                values.add(Double.doubleToLongBits(heights.getHeightAt(x, z, size)));
            }
        }
        return values;
    }

    private static void scale() {
        var source = pixels();
        var heights = new ImageHeightmap(source);
        for (int side : new int[]{1, 2, 3, 6}) record("scale-" + side, samples(heights, side));
        double prior = heights.getHeightAt(0, 5, 6);
        source.setRGB(0, 0, 0xffffffff);
        assert heights.getHeightAt(0, 5, 6) == prior;
        heights.getHeightAt(0, 0, 1);
        record("resample", List.of(prior, heights.getHeightAt(0, 5, 6)));
        var errors = new ArrayList<String>();
        for (var point : List.of(new int[]{-1, 0, 2}, new int[]{1, 2, 2}, new int[]{0, 0, 0})) {
            try {
                throw new AssertionError(heights.getHeightAt(point[0], point[1], point[2]));
            } catch (RuntimeException expected) {
                errors.add(expected.getClass().getSimpleName());
            }
        }
        record("bounds", errors);
    }

    private static final class Notes extends AssetLoader<String> {
        private final Set<String> suffixes;
        private int reads;

        Notes(WorldEdit api, Path directory, Set<String> suffixes) {
            super(api, directory);
            this.suffixes = suffixes;
        }

        @Override public Set<String> getAllowedExtensions() { return suffixes; }
        @Override protected String loadAssetFromPath(Path file) throws IOException {
            if (!Files.isRegularFile(file)) return null;
            reads++;
            return Files.readString(file);
        }
    }

    private static void read(WorldEdit api, Path dir, AssetLoaders assets) throws Exception {
        var file = dir.resolve("local image.png");
        assert ImageIO.write(pixels(), "png", file.toFile());
        var loader = assets.getAssetLoader(ImageHeightmap.class, "local image").orElseThrow();
        assert loader instanceof ImageHeightmapLoader;
        assert assets.getAssetLoader(ImageHeightmap.class, "local image.png").orElseThrow() == loader;
        assert assets.getAssetLoader(ImageHeightmap.class, "missing").isEmpty();
        record("formats", new TreeSet<>(loader.getAllowedExtensions()));
        var map = new AssetLoadTask<>(loader, "local image.png").call();
        assert map != null && map == loader.getAsset("local image.png");
        record("png", samples(map, 4));
        var imageLoader = (ImageHeightmapLoader) loader;
        assert imageLoader.loadAssetFromPath(dir.resolve("missing.png")) == null;
        record("direct", samples(imageLoader.loadAssetFromPath(file), 2));

        var old = assets.getAssetLoaders();
        var first = new Notes(api, dir, Set.of("note"));
        var second = new Notes(api, dir, Set.of("note", "memo"));
        assets.registerAssetLoader(first, String.class);
        assets.registerAssetLoader(second, String.class);
        Files.writeString(dir.resolve("a.note"), "before");
        Files.writeString(dir.resolve("b.memo"), "second");
        assert assets.getAssetLoader(String.class, "a").orElseThrow() == first;
        assert assets.getAssetLoader(String.class, "b.memo").orElseThrow() == second;
        record("registry", List.of(old.size(), assets.getAssetLoaders().size(),
            assets.getAssetLoaders(String.class).size(), assets.getAssetLoaders(Integer.class).size()));
        record("files", assets.getFilesForAsset(String.class).stream()
            .map(entry -> entry.getFileName().toString()).sorted().toList());
        var original = first.getAsset("a.note");
        Files.writeString(dir.resolve("a.note"), "after");
        record("reuse", List.of(original, new AssetLoadTask<>(first, "a.note").call(),
            first.getAsset("a"), first.reads));
        assert first.getAsset("later.note") == null;
        Files.writeString(dir.resolve("later.note"), "available");
        record("retry", new AssetLoadTask<>(first, "later.note").call());
        try {
            old.clear();
            throw new AssertionError("Mutable registration snapshot");
        } catch (UnsupportedOperationException expected) {
            assert old.size() == 1;
        }
    }

    public static void main(String[] args) throws Exception {
        scale();
        var root = Files.createDirectory(Path.of("asset profile")).toAbsolutePath();
        var config = new LocalConfiguration() {
            @Override public Path getWorkingDirectoryPath() { return root; }
            @Override public void load() {}
        };
        var provider = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:assets";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL);
                case "getConfiguration" -> config;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        var api = WorldEdit.getInstance();
        var assets = api.getAssetLoaders();
        assert assets.getAssetLoaders().isEmpty();
        api.getPlatformManager().register(provider);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            assert api.getAssetLoaders() == assets;
            read(api, root.resolve("assets"), assets);
            assets.uninit();
            record("cleared", List.of(assets.getAssetLoaders().size(),
                assets.getAssetLoaders(String.class).size(), assets.getAssetLoaders(ImageHeightmap.class).size()));
            assets.init();
            record("rebound", assets.getAssetLoader(ImageHeightmap.class, "local image").isPresent());
        } finally {
            api.getPlatformManager().unregister(provider);
        }
        record("inactive", assets.getAssetLoaders(ImageHeightmap.class).size());
    }
}
