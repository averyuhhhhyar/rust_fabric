// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry;

import com.sk89q.worldedit.WorldEdit;
import java.util.Collection;
import java.util.Collections;
import java.util.HashMap;
import java.util.Iterator;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

/** Platform registry with live JVM object identity and read-only collection views. */
public class Registry<V extends Keyed> implements Iterable<V>, Keyed {
    public static final Registry<Registry<?>> REGISTRY = new Registry<>("registry", "registry");

    private final Map<String, V> map = new HashMap<>();
    private final String name;
    private final String id;
    private final boolean checkInitialized;

    @Deprecated
    public Registry(String name) { this(name, false); }

    @Deprecated
    public Registry(String name, boolean checkInitialized) {
        this(name, name.toLowerCase(Locale.ROOT).replace(' ', '_'), checkInitialized);
    }

    public Registry(String name, String id) { this(name, id, false); }

    public Registry(String name, String id, boolean checkInitialized) {
        this.id = id;
        this.name = name;
        this.checkInitialized = checkInitialized;
    }

    public String getName() { return name; }

    @Override
    public String id() { return id; }

    private static void checkKey(String key) {
        if (!key.equals(key.toLowerCase(Locale.ROOT))) {
            throw new IllegalStateException("key must be lowercase: " + key);
        }
    }

    public V get(String key) {
        checkKey(key);
        if (checkInitialized && !WorldEdit.getInstance().getPlatformManager().isInitialized()) {
            throw new IllegalStateException("WorldEdit is not initialized yet.");
        }
        return map.get(key);
    }

    public V register(String key, V value) {
        Objects.requireNonNull(key, "key");
        Objects.requireNonNull(value, "value");
        checkKey(key);
        if (map.putIfAbsent(key, value) != null) {
            throw new IllegalStateException("key '" + key + "' already has an associated " + name);
        }
        return value;
    }

    public void clear() { map.clear(); }

    public Set<String> keySet() { return Collections.unmodifiableSet(map.keySet()); }

    public Collection<V> values() { return Collections.unmodifiableCollection(map.values()); }

    @Override
    public Iterator<V> iterator() { return map.values().iterator(); }
}
