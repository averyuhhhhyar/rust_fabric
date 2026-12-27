// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.translation;

import com.google.gson.JsonParser;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.renderer.TranslatableComponentRenderer;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import dev.rustfabric.worldedit.LanguageAssets;
import dev.rustfabric.worldedit.LocalPaths;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.text.MessageFormat;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.PropertyResourceBundle;
import java.util.function.Consumer;

/** Cache one snapshot per locale and keep application callbacks outside the cache lock. */
public class TranslationManager {
    private static final System.Logger LOG = System.getLogger(TranslationManager.class.getName());
    private static final int MAX_BYTES = 2 << 20;
    private final ArchiveUnpacker archives;
    private final ResourceLoader resources;
    private final Path local;
    private final Path bundled;
    private final URL defaults;
    private final TranslatableComponentRenderer<Locale> renderer =
        TranslatableComponentRenderer.from(this::lookup);
    private final Map<Locale, Map<String, MessageFormat>> loaded = new HashMap<>();
    private final List<Consumer<Locale>> listeners = new ArrayList<>();
    private Path overlay;
    private volatile Locale fallback = Locale.ENGLISH;

    public TranslationManager(ArchiveUnpacker archives, ResourceLoader resources) throws IOException {
        this.archives = Objects.requireNonNull(archives);
        this.resources = Objects.requireNonNull(resources);
        local = LocalPaths.local(resources.getLocalResource("lang"), "Language directory");
        defaults = resources.getRootResource("lang/strings.json");
        var zip = resources.getRootResource("lang/i18n.zip");
        // The Rust distribution carries the pinned English messages without a locale archive.
        bundled = zip == null ? null : archives.unpackArchive(zip);
    }

    public static String makeTranslationKey(String type, String id) {
        String[] pieces = id.split(":", 2);
        return type + "." + pieces[0] + "." + pieces[1].replace('/', '.');
    }

    public void reload() {
        try {
            var zip = LocalPaths.local(resources.getLocalResource("lang/i18n.zip"), "Language archive");
            var next = Files.exists(zip, LinkOption.NOFOLLOW_LINKS)
                ? archives.unpackArchive(zip.toUri().toURL()) : null;
            synchronized (loaded) {
                overlay = next;
                loaded.clear();
            }
        } catch (IOException failure) {
            throw new UncheckedIOException(failure);
        }
    }

    public void addLocaleChangeListener(Consumer<Locale> listener, boolean includePreviouslyLoaded) {
        List<Locale> ready;
        synchronized (loaded) {
            listeners.add(Objects.requireNonNull(listener));
            if (!includePreviouslyLoaded) return;
            ready = List.copyOf(loaded.keySet());
        }
        ready.forEach(listener);
    }

    public Component convertText(Component component, Locale locale) {
        return renderer.render(component, locale);
    }

    public void setDefaultLocale(Locale locale) {
        fallback = Objects.requireNonNull(locale);
    }

    private MessageFormat lookup(Locale locale, String key) {
        var base = fallback;
        var found = messages(locale).get(key);
        if (found == null && !locale.equals(base)) {
            if (!locale.getCountry().isEmpty()) found = messages(Locale.of(locale.getLanguage())).get(key);
            if (found == null) found = messages(base).get(key);
        }
        // MessageFormat instances are mutable. Each render owns its instance.
        return found == null ? null : (MessageFormat) found.clone();
    }

    private Map<String, MessageFormat> messages(Locale locale) {
        Map<String, MessageFormat> result;
        List<Consumer<Locale>> notify;
        synchronized (loaded) {
            var current = loaded.get(locale);
            if (current != null) return current;
            try {
                result = read(locale);
            } catch (IOException | RuntimeException invalid) {
                LOG.log(System.Logger.Level.WARNING, "Unable to load language {0}", locale);
                loaded.put(locale, Map.of());
                return Map.of();
            }
            loaded.put(locale, result);
            notify = List.copyOf(listeners);
        }
        for (var listener : notify) {
            try {
                listener.accept(locale);
            } catch (RuntimeException failure) {
                LOG.log(System.Logger.Level.WARNING, "Language listener failed", failure);
            }
        }
        return result;
    }

    private Map<String, MessageFormat> read(Locale locale) throws IOException {
        var entries = new HashMap<String, String>();
        String name = "strings.json";
        if (locale.equals(fallback)) {
            if (defaults != null) {
                try (var stream = LanguageAssets.open(defaults)) {
                    merge(entries, stream);
                }
            } else {
                packaged(entries, "");
            }
        } else {
            String code = locale.getLanguage();
            if (!locale.getCountry().isEmpty()) code += "-" + locale.getCountry();
            if (!code.matches("[A-Za-z0-9-]*")) throw new IOException("Invalid locale");
            if (!code.isEmpty()) name = code + "/" + name;
            if (bundled != null) merge(entries, bundled.resolve(name));
            else if (!code.isEmpty()) packaged(entries, "_" + code.replace('-', '_'));
        }
        if (overlay != null) merge(entries, overlay.resolve(name));
        merge(entries, local.resolve(name));
        var formats = new HashMap<String, MessageFormat>();
        entries.forEach((key, value) -> {
            try {
                formats.put(key, new MessageFormat(value.replace("'", "''"), locale));
            } catch (IllegalArgumentException invalid) {
                LOG.log(System.Logger.Level.WARNING, "Invalid format in language {0}", locale);
            }
        });
        return Map.copyOf(formats);
    }

    // Select the exact locale only. Loading parent keys here would let
    // bundled English text hide an explicit override for the language.
    private static void packaged(Map<String, String> entries, String suffix) throws IOException {
        var name = "/com/sk89q/worldedit/util/formatting/parser" + suffix + ".properties";
        try (var in = TranslationManager.class.getResourceAsStream(name)) {
            if (in == null) return;
            var messages = new PropertyResourceBundle(in);
            for (String key : messages.keySet()) entries.put(key, messages.getString(key));
        }
    }

    private static void merge(Map<String, String> entries, Path path) throws IOException {
        var source = LocalPaths.local(path, "Language file");
        if (!Files.exists(source, LinkOption.NOFOLLOW_LINKS)) return;
        try (var stream = LanguageAssets.open(source.toUri().toURL())) {
            merge(entries, stream);
        }
    }

    private static void merge(Map<String, String> entries, InputStream input) throws IOException {
        var bytes = input.readNBytes(MAX_BYTES + 1);
        if (bytes.length > MAX_BYTES) throw new IOException("Oversized translation file");
        var data = JsonParser.parseString(new String(bytes, StandardCharsets.UTF_8)).getAsJsonObject();
        for (var item : data.entrySet()) {
            String value = item.getValue().getAsString();
            if (!value.isEmpty()) entries.put(item.getKey(), value);
        }
    }
}
