// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io;

import com.google.common.collect.HashMultimap;
import com.google.common.collect.Multimap;
import com.google.common.collect.Multimaps;
import com.sk89q.worldedit.WorldEdit;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.Locale;
import java.util.Objects;
import java.util.function.Supplier;

public class ClipboardFormats {
    private static final HashMap<String, ClipboardFormat> names = new HashMap<>();
    private static final Multimap<String, ClipboardFormat> extensions = HashMultimap.create();
    private static final ArrayList<ClipboardFormat> formats = new ArrayList<>();

    static {
        for (var format : BuiltInClipboardFormat.values()) registerClipboardFormat(format);
    }

    private ClipboardFormats() {}

    public static void registerClipboardFormat(ClipboardFormat format) {
        for (String alias : format.getAliases()) {
            String key = alias.toLowerCase(Locale.ROOT);
            var previous = names.putIfAbsent(key, format);
            if (previous != null) {
                WorldEdit.logger.warn(format.getClass().getName() + " cannot override existing alias '" + key
                        + "' used by " + previous.getClass().getName());
            }
        }
        for (String ext : format.getFileExtensions()) extensions.put(ext.toLowerCase(Locale.ROOT), format);
        formats.add(format);
    }

    public static ClipboardFormat findByAlias(String alias) {
        return names.get(alias.toLowerCase(Locale.ROOT).trim());
    }

    @Deprecated
    public static ClipboardFormat findByFile(File file) { return findByPath(file.toPath()); }

    public static ClipboardFormat findByPath(Path path) {
        Objects.requireNonNull(path);
        for (var format : formats) {
            if (format.isFormat(path)) return format;
        }
        return null;
    }

    public static ClipboardFormat findByInputStream(Supplier<InputStream> source) {
        for (var format : formats) {
            try (var input = source.get()) {
                if (format.isFormat(input)) return format;
            } catch (IOException failedClose) {
                // Each detector receives a fresh stream, including after failed close.
            }
        }
        return null;
    }

    public static Multimap<String, ClipboardFormat> getFileExtensionMap() {
        return Multimaps.unmodifiableMultimap(extensions);
    }

    public static String[] getFileExtensionArray() { return extensions.keySet().toArray(String[]::new); }

    public static Collection<ClipboardFormat> getAll() { return Collections.unmodifiableCollection(formats); }
}
