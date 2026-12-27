// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.util;

import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;
import com.sk89q.worldedit.registry.Registry;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.block.BlockCategory;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;

/** Completion over plugin-supplied registries. Keep their iteration order and value parsers. */
public final class SuggestionHelper {
    private SuggestionHelper() {}

    // Qualified searches require a longer match. Bare default-namespace names
    // deliberately keep exact matches alongside longer names.
    private static boolean strictPrefix(String key, String term, int first) {
        return key.length() - first > term.length() && key.regionMatches(true, first, term, 0, term.length());
    }

    public static <V extends Keyed> Stream<String> getRegistrySuggestions(Registry<V> registry, String input) {
        if (registry instanceof NamespacedRegistry<V> namespaced) {
            return getNamespacedRegistrySuggestions(namespaced, input);
        }
        // Plain registries capture their current matches before returning the stream.
        return registry.keySet().stream().filter(key -> strictPrefix(key, input, 0)).toList().stream();
    }

    public static <V extends Keyed> Stream<String> getNamespacedRegistrySuggestions(
            NamespacedRegistry<V> registry, String input) {
        String term = input.toLowerCase(Locale.ROOT);
        if (term.isEmpty() || term.equals(":")) {
            var spaces = registry.getKnownNamespaces();
            if (spaces.size() != 1) return spaces.stream().map(name -> name + ":");
            int first = spaces.iterator().next().length() + 1;
            return registry.keySet().stream().map(key -> key.substring(first));
        }
        var keys = registry.keySet().stream();
        int colon = term.indexOf(':');
        if (colon == 0) {
            String path = term.substring(1);
            return keys.filter(key -> strictPrefix(key, path, key.indexOf(':') + 1));
        }
        if (colon > 0) return keys.filter(key -> strictPrefix(key, term, 0));
        String fallback = registry.getDefaultNamespace() + ":";
        return Stream.concat(
            keys.filter(key -> key.startsWith(fallback + term)).map(key -> key.substring(fallback.length())),
            registry.getKnownNamespaces().stream().filter(name -> name.startsWith(term)).map(name -> name + ":")
        );
    }

    public static Stream<String> getBlockPropertySuggestions(String block, BlockType type, String properties) {
        if (type == null || !properties.equals(properties.toLowerCase(Locale.ROOT))) return Stream.empty();
        var available = type.getPropertyMap();
        var assigned = new HashSet<String>();
        int first = 0;
        for (int end; (end = properties.indexOf(',', first)) >= 0; first = end + 1) {
            String[] pair = properties.substring(first, end).split("=");
            if (pair.length != 2) return Stream.empty();
            Property<?> property = available.get(pair[0]);
            if (property == null) return Stream.empty();
            try {
                property.getValueFor(pair[1]);
            } catch (IllegalArgumentException invalid) {
                return Stream.empty();
            }
            assigned.add(property.name());
        }
        String prefix = block.toLowerCase(Locale.ROOT) + "[" + properties.substring(0, first);
        String[] pair = properties.substring(first).split("=");
        if (pair.length == 1) return names(available, assigned, prefix, pair[0]);
        if (pair.length == 0) return Stream.empty();
        var property = available.get(pair[0]);
        if (property == null) return available.keySet().stream().map(prefix::concat);
        String key = prefix + property.name() + "=";
        List<String> values = values(property).toList();
        var matches = values.stream().filter(value -> value.startsWith(pair[1])).toList();
        if (matches.size() == 1 && pair[1].equals(matches.getFirst())) {
            String complete = key + pair[1];
            return values.size() > 1 ? Stream.of(complete + "] ", complete + ",") : Stream.of(complete + "] ");
        }
        return (matches.isEmpty() ? values : matches).stream().map(key::concat);
    }

    private static Stream<String> names(Map<String, ? extends Property<?>> available, Set<String> assigned,
                                        String prefix, String partial) {
        var unused = available.keySet().stream().filter(name -> !assigned.contains(name)).toList();
        var matches = unused.stream().filter(name -> name.startsWith(partial)).toList();
        if (matches.size() == 1) {
            var property = available.get(matches.getFirst());
            String key = prefix + property.name() + "=";
            return values(property).map(key::concat);
        }
        if (matches.isEmpty()) return unused.stream().map(name -> prefix + name + "=");
        return matches.stream().map(name -> prefix + available.get(name).name() + "=");
    }

    private static Stream<String> values(Property<?> property) {
        return property.values().stream().map(value -> value.toString().toLowerCase(Locale.ROOT));
    }


    public static Stream<String> getBlockCategorySuggestions(String tag, boolean allowRandom) {
        if (tag.isEmpty() || tag.equals("#")) return allowRandom ? Stream.of("##", "##*") : Stream.of("##");
        if (!tag.startsWith("##")) return Stream.empty();
        String prefix = allowRandom && tag.startsWith("##*") ? "##*" : "##";
        var names = getNamespacedRegistrySuggestions(BlockCategory.REGISTRY, tag.substring(prefix.length()));
        var values = names.map(prefix::concat);
        return allowRandom && tag.equals("##") ? Stream.concat(Stream.of("##*"), values) : values;
    }
}
