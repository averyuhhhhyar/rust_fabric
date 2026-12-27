// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry;

import java.util.HashSet;
import java.util.Set;
import java.util.function.Supplier;

/** The same mutable set remains observable across invalidation and reload. */
public abstract class Category<T extends Keyed> implements Keyed {
    protected final String id;
    private final Set<T> members = new HashSet<>();
    private final Supplier<Set<T>> source;
    private boolean loaded;

    public Category(String id) { this(id, null); }

    public Category(String id, Supplier<Set<T>> source) {
        this.id = id;
        this.source = source;
    }

    @Override
    public final String id() { return id; }

    public final Set<T> getAll() {
        if (!loaded) {
            members.addAll(load());
            loaded = true;
        }
        return members;
    }

    @Deprecated
    protected Set<T> load() {
        if (source == null) {
            throw new IllegalStateException("load() should be overriden or a supplier should be provided in the constructor.");
        }
        return source.get();
    }

    public boolean contains(T value) { return getAll().contains(value); }

    public void invalidateCache() {
        loaded = false;
        members.clear();
    }

    @Override
    public String toString() { return id; }
}
