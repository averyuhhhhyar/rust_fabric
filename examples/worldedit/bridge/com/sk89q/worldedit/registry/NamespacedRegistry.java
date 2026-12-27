// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry;

import java.util.Collections;
import java.util.HashSet;
import java.util.Objects;
import java.util.Set;

/** Only lookup may omit a namespace. The namespace history survives clear(). */
public final class NamespacedRegistry<V extends Keyed> extends Registry<V> {
    private final String defaultNamespace;
    private final Set<String> namespaces = new HashSet<>();

    @Deprecated
    public NamespacedRegistry(String name) { this(name, false); }

    @Deprecated
    public NamespacedRegistry(String name, boolean checkInitialized) {
        this(name, "minecraft", checkInitialized);
    }

    @Deprecated
    public NamespacedRegistry(String name, String defaultNamespace) {
        this(name, defaultNamespace, false);
    }

    @Deprecated
    public NamespacedRegistry(String name, String defaultNamespace, boolean checkInitialized) {
        super(name, checkInitialized);
        this.defaultNamespace = defaultNamespace;
    }

    public NamespacedRegistry(String name, String id, String defaultNamespace) {
        this(name, id, defaultNamespace, false);
    }

    public NamespacedRegistry(String name, String id, String defaultNamespace, boolean checkInitialized) {
        super(name, id, checkInitialized);
        this.defaultNamespace = defaultNamespace;
    }

    @Override
    public V get(String key) {
        return super.get(key.contains(":") ? key : defaultNamespace + ':' + key);
    }

    @Override
    public V register(String key, V value) {
        int separator = Objects.requireNonNull(key, "key").indexOf(':');
        if (separator < 1) throw new IllegalStateException("key is not namespaced");
        V result = super.register(key, value);
        namespaces.add(key.substring(0, separator));
        return result;
    }

    public Set<String> getKnownNamespaces() { return Collections.unmodifiableSet(namespaces); }

    public String getDefaultNamespace() { return defaultNamespace; }
}
