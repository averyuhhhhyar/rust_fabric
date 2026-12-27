// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.MaxRadiusException;
import com.sk89q.worldedit.UnknownDirectionException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.PlatformReadyEvent;
import com.sk89q.worldedit.event.platform.PlatformUnreadyEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;

public final class ArgumentChecks {
    private ArgumentChecks() {}

    private static void record(String label, Object value) {
        System.out.println("RF_RESULT " + label + " " + value);
    }

    // The stock platform uses its own translations. Never load this class on the candidate.
    private static final class Messages {
        private static TranslationManager manager;
        static Object get() throws IOException {
            if (manager == null) {
                var root = Path.of("translations");
                manager = new TranslationManager(new ArchiveUnpacker(root.resolve("archives")), root::resolve);
            }
            return manager;
        }
    }

    private static Platform provider(LocalConfiguration config) {
        return (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(), new Class<?>[]{Platform.class},
            (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:arguments";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.WORLD_EDITING, Preference.NORMAL);
                case "getRegistries" -> BundledRegistries.getInstance();
                case "getTranslationManager" -> Messages.get();
                case "getConfiguration" -> config;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
    }

    private static String query(Player player, String name, boolean diagonal) {
        var api = WorldEdit.getInstance();
        try {
            var point = diagonal ? api.getDiagonalDirection(player, name) : api.getDirection(player, name);
            return point.x() + "," + point.y() + "," + point.z();
        } catch (UnknownDirectionException error) {
            var message = (TranslatableComponent) error.getRichMessage();
            assert message.key().equals("worldedit.error.unknown-direction");
            assert ((TextComponent) message.args().getFirst()).content().equals(error.getDirection());
            String prefix = Locale.getDefault().getLanguage().equals("tr") ? "Bilinmeyen yön: " : "Unknown direction: ";
            assert error.getMessage().equals(prefix + error.getDirection()) : error;
            // Compare code units even for unpaired surrogates and embedded line breaks.
            return "error" + error.getDirection().chars().boxed().toList();
        }
    }

    private static void directions() {
        for (String word : List.of("NORTH", "EAST", "SOUTH", "WEST", "UP", "DOWN")) {
            var aliases = new ArrayList<String>();
            for (int i = 1; i <= word.length(); i++) aliases.add(query(null, word.substring(0, i), false));
            record(word, aliases);
        }
        for (String y : List.of("north", "south")) {
            for (String x : List.of("west", "east")) {
                var aliases = new ArrayList<String>();
                for (int i = 1; i <= y.length(); i++) {
                    for (int j = 1; j <= x.length(); j++) {
                        aliases.add(query(null, y.substring(0, i) + x.substring(0, j), true));
                    }
                }
                record(y + x, aliases);
            }
        }
        record("rejection", List.of("nOrW", "NE", "sOuThW", "NNE", "EASTWEST", "", " R", "FORWARDS",
            "northwests", "🥾", "\ud800", "UP\n", "M", "RIGHT").stream().map(s -> query(null, s, false)).toList());
        var offsets = new ArrayList<Integer>();
        var answers = new ArrayList<String>();
        for (var bearing : List.of(Direction.UP, Direction.DOWN, Direction.NORTH, Direction.NORTHWEST,
                Direction.WEST_NORTHWEST)) {
            var player = (Player) Proxy.newProxyInstance(Player.class.getClassLoader(), new Class<?>[]{Player.class},
                (self, method, args) -> {
                    if (!method.getName().equals("getCardinalDirection") || args.length != 1) {
                        throw new AssertionError(method);
                    }
                    offsets.add((Integer) args[0]);
                    return bearing;
                });
            for (String word : List.of("m", "Me", "F", "forward", "B", "back", "l", "left", "R", "RIGHT")) {
                answers.add(query(player, word, true));
            }
            answers.add(query(player, "m", false));
            answers.add(query(player, "e", false));
        }
        record("offsets", offsets);
        record("bearings", answers);
    }

    private static String check(WorldEdit api, double radius, boolean brush) {
        try {
            if (brush) api.checkMaxBrushRadius(radius);
            else api.checkMaxRadius(radius);
            return "ok";
        } catch (MaxRadiusException e) {
            assert e.getMessage() == null && e.getRichMessage() == null;
            return e.getClass().getSimpleName();
        }
    }

    private static void limits(WorldEdit api, LocalConfiguration config) {
        record("defaults", List.of(config.maxRadius, config.maxBrushRadius));
        for (int limit : new int[]{-1, 0, 7, Integer.MAX_VALUE}) {
            config.maxRadius = limit;
            config.maxBrushRadius = limit / 2;
            var values = new ArrayList<String>();
            for (double value : new double[]{Double.NEGATIVE_INFINITY, -1, 0, config.maxBrushRadius,
                    Math.nextUp((double) config.maxBrushRadius), limit, Math.nextUp((double) limit),
                    Double.POSITIVE_INFINITY, Double.NaN}) {
                values.add(check(api, value, true));
                values.add(check(api, value, false));
            }
            record("radius-" + limit, values);
        }
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws Exception {
        var api = WorldEdit.getInstance();
        record("early", api.getDirection(null, "UP"));
        Path absolute = Path.of("global").toAbsolutePath();
        assert api.getWorkingDirectoryPath(absolute.toString()).equals(absolute);
        var config = new LocalConfiguration() {
            @Override public void load() {}
            @Override public Path getWorkingDirectoryPath() { return Path.of("profile", "base"); }
        };
        var platform = provider(config);
        var previous = Locale.getDefault();
        Locale.setDefault(Locale.US);
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            api.getEventBus().post(new PlatformReadyEvent(platform));
            record("active", api.getExecutorService() == api.getPlatformManager().getExecutorService());
            assert config.getWorkingDirectory().toPath().equals(config.getWorkingDirectoryPath());
            assert api.getWorkingDirectoryFile("../user path").toPath().equals(api.getWorkingDirectoryPath("../user path"));
            record("relative", api.getWorkingDirectoryPath("../user path"));
            limits(api, config);
            directions();
            Locale.setDefault(Locale.forLanguageTag("tr"));
            record("locale", query(null, "RIGHT", false));
        } finally {
            api.getEventBus().post(new PlatformUnreadyEvent(platform));
            api.getPlatformManager().unregister(platform);
            Locale.setDefault(previous);
        }
        try {
            api.getExecutorService();
            throw new AssertionError("inactive platform retained executor");
        } catch (IllegalStateException expected) {
            record("inactive", expected.getClass().getSimpleName());
        }
    }
}
