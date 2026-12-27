// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.share;

import com.sk89q.worldedit.WorldEdit;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.Locale;
import java.util.Objects;

public class ClipboardShareDestinations {
    private static final HashMap<String, ClipboardShareDestination> names = new HashMap<>();
    private static final ArrayList<ClipboardShareDestination> destinations = new ArrayList<>();

    static {
        for (var service : BuiltInClipboardShareDestinations.values()) registerClipboardShareDestination(service);
    }

    private ClipboardShareDestinations() {}

    public static void registerClipboardShareDestination(ClipboardShareDestination destination) {
        Objects.requireNonNull(destination);
        if (!destination.supportsFormat(destination.getDefaultFormat())) {
            throw new IllegalStateException("Destination must accept its default format");
        }
        for (String alias : destination.getAliases()) {
            String key = alias.toLowerCase(Locale.ROOT);
            var owner = names.putIfAbsent(key, destination);
            if (owner != null) {
                WorldEdit.logger.warn(destination.getClass().getName() + " cannot override existing alias '" + key
                        + "' used by " + owner.getClass().getName());
            }
        }
        destinations.add(destination);
    }

    public static ClipboardShareDestination findByAlias(String alias) {
        return names.get(alias.toLowerCase(Locale.ROOT).trim());
    }

    public static Collection<ClipboardShareDestination> getAll() {
        return Collections.unmodifiableCollection(destinations);
    }
}
