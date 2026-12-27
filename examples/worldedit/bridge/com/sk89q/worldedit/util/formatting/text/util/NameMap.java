// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.text.util;

import java.util.HashMap;
import java.util.Map;
import java.util.Optional;
import java.util.function.Function;

/** Case-sensitive WorldEdit spelling, independent of the Java enum identifier. */
public final class NameMap<E extends Enum<E>> {
    private final Map<String, E> byName = new HashMap<>();
    private final Map<E, String> names = new HashMap<>();

    private NameMap(E[] values, Function<E, String> spelling) {
        for (E value : values) {
            String key = spelling.apply(value);
            if (byName.put(key, value) != null) throw new IllegalArgumentException("Duplicate name " + key);
            names.put(value, key);
        }
    }

    public static <E extends Enum<E>> NameMap<E> create(Class<E> type, Function<E, String> spelling) {
        return create(type.getEnumConstants(), spelling);
    }

    public static <E extends Enum<E>> NameMap<E> create(E[] values, Function<E, String> spelling) {
        return new NameMap<>(values, spelling);
    }

    public String name(E value) { return names.get(value); }
    public Optional<E> value(String name) { return Optional.ofNullable(byName.get(name)); }
    public Optional<E> get(String name) { return value(name); }
}
