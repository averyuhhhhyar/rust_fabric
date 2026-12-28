// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.util.formatting.WorldEditText;
import com.sk89q.worldedit.util.formatting.text.KeybindComponent;
import com.sk89q.worldedit.util.formatting.text.ScoreComponent;
import com.sk89q.worldedit.util.formatting.text.SelectorComponent;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeSet;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/** Local language packs, fallback and cache invalidation. No network or external packs. */
public final class TranslationChecks {
    private static void record(String label, Object value) {
        System.out.println("RF_RESULT " + label + " " + value);
    }

    private static void zip(Path file, String locale, String values) throws IOException {
        try (var archive = new ZipOutputStream(Files.newOutputStream(file))) {
            archive.putNextEntry(new ZipEntry(locale + "/"));
            archive.closeEntry();
            archive.putNextEntry(new ZipEntry(locale + "/strings.json"));
            archive.write(values.getBytes(StandardCharsets.UTF_8));
        }
    }

    private static String message(String key, Locale locale) {
        return WorldEditText.reduceToText(TranslatableComponent.of(key, TextComponent.of("A😺")), locale);
    }

    private static Platform platform(TranslationManager manager) {
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        return (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:languages";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL);
                case "getTranslationManager" -> manager;
                case "getConfiguration" -> config;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
    }

    @SuppressWarnings("removal")
    public static void main(String[] args) throws Exception {
        var api = WorldEdit.getInstance();
        api.loadMappings();
        var root = Files.createDirectory(Path.of("locale resources"));
        var builtin = Files.createDirectories(root.resolve("bundled/lang"));
        var local = Files.createDirectories(root.resolve("user/lang"));
        var region = Files.createDirectories(local.resolve("fr-CA"));
        var zip = builtin.resolve("i18n.zip");
        zip(zip, "fr", """
            {"hello":"L'accueil {0}", "secondary":"deux", "other":"autre"}
            """);
        Files.writeString(builtin.resolve("strings.json"), """
            {"hello":"Hello {0}", "base":"Only {0}"}
            """);
        Files.writeString(region.resolve("strings.json"), """
            {"hello":"Salut {0}", "other":""}
            """);
        var loader = new ResourceLoader() {
            @Override public Path getLocalResource(String name) { return root.resolve("user").resolve(name); }
            @Override public URL getRootResource(String name) throws IOException {
                return root.resolve("bundled").resolve(name).toUri().toURL();
            }
        };
        var archives = new ArchiveUnpacker(root.resolve("archives"));
        var manager = new TranslationManager(archives, loader);
        var provider = platform(manager);
        api.getPlatformManager().register(provider);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            assert api.getTranslationManager() == manager && provider.getTranslationManager() == manager;
            var chat = KeybindComponent.of("jump").append(SelectorComponent.of("@s"))
                .append(ScoreComponent.of("player", "points", "42"));
            assert WorldEditText.reduceToText(chat, Locale.FRANCE).equals("jump@s42");
            record("key", TranslationManager.makeTranslationKey("item", "example:path/leaf"));
            var location = archives.unpackArchive(zip.toUri().toURL());
            assert Files.isRegularFile(location.resolve("fr/strings.json"));
            if (location.getFileSystem().supportedFileAttributeViews().contains("posix")) {
                assert Files.getPosixFilePermissions(location.resolve("fr"))
                        .equals(PosixFilePermissions.fromString("rwx------"));
                assert Files.getPosixFilePermissions(location.resolve("fr/strings.json"))
                        .equals(PosixFilePermissions.fromString("rw-------"));
            }
            record("reuse", archives.unpackArchive(zip.toUri().toURL()).equals(location));
            var loads = new ArrayList<Locale>();
            manager.addLocaleChangeListener(loads::add, false);
            record("country", message("hello", Locale.CANADA_FRENCH));
            record("language", message("hello", Locale.FRANCE));
            record("skip-empty", message("other", Locale.CANADA_FRENCH));
            record("fallback", message("base", Locale.CANADA_FRENCH));
            var nested = TranslatableComponent.of("outer", TextComponent.of("a"),
                TranslatableComponent.of("inner", TextComponent.of("b"))).append(TextComponent.of("!"));
            record("unknown", List.of(message("unknown", Locale.CANADA_FRENCH),
                WorldEditText.reduceToText(TranslatableComponent.of("empty"), Locale.FRENCH),
                WorldEditText.reduceToText(nested, Locale.FRENCH)));
            var existing = new TreeSet<String>();
            manager.addLocaleChangeListener(locale -> existing.add(locale.toString()), true);
            record("initial", List.of(List.copyOf(loads), existing.toString()));
            zip(local.resolve("i18n.zip"), "fr", """
                {"hello":"archive {0}", "secondary":"archive second"}
                """);
            Files.writeString(local.resolve("strings.json"), """
                {"base":"Replaced {0}"}
                """);
            var flat = Files.createDirectories(local.resolve("fr"));
            Files.writeString(flat.resolve("strings.json"), """
                {"hello":"flat {0}"}
                """);
            record("cached", List.of(message("hello", Locale.FRANCE), message("base", Locale.ENGLISH)));
            manager.reload();
            record("reloaded", List.of(message("hello", Locale.FRANCE),
                message("secondary", Locale.FRENCH), message("base", Locale.ENGLISH)));
            try (var workers = Executors.newFixedThreadPool(3)) {
                var calls = new ArrayList<java.util.concurrent.Future<String>>();
                for (int i = 0; i < 36; ++i) {
                    calls.add(workers.submit(() -> message("hello", Locale.FRENCH)));
                }
                for (var call : calls) assert call.get(5, TimeUnit.SECONDS).equals("flat A😺");
                record("concurrent", calls.size());
            }
            manager.setDefaultLocale(Locale.GERMAN);
            manager.reload();
            record("default", message("base", Locale.GERMANY));
        } finally {
            api.getPlatformManager().unregister(provider);
        }
    }
}
