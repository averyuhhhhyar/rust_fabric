// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.concurrency;

import java.util.function.Supplier;

/** Publish one successful result, even null, and retry failed computations. */
public final class LazyReference<T> {
    private final Object lock = new Object();
    private volatile Supplier<T> pending;
    private T value;

    private LazyReference(Supplier<T> pending, T value) {
        this.value = value;
        this.pending = pending;
    }

    public static <T> LazyReference<T> from(Supplier<T> computation) {
        return new LazyReference<>(() -> computation.get(), null);
    }

    public static <T> LazyReference<T> computed(T value) {
        return new LazyReference<>(null, value);
    }

    public T getValue() {
        if (pending == null) return value;
        synchronized (lock) {
            if (pending != null) {
                value = pending.get();
                pending = null;
            }
            return value;
        }
    }
}
