// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.lifecycle;

import java.util.Objects;
import java.util.Optional;

public final class SimpleLifecycled<T> implements Lifecycled<T> {
    private final LifecycledCallbackHandler<T> events = new LifecycledCallbackHandler<>(this);
    private volatile T current;
    private long revision;

    private SimpleLifecycled(T initial) { current = initial; }
    public static <T> SimpleLifecycled<T> valid(T value) { return new SimpleLifecycled<>(Objects.requireNonNull(value)); }
    public static <T> SimpleLifecycled<T> invalid() { return new SimpleLifecycled<>(null); }

    public void newValue(T value) {
        long expected = revision + 1;
        invalidate();
        // An invalidation listener can publish its own replacement before returning.
        if (revision != expected) return;
        events.transition(true, () -> {
            current = Objects.requireNonNull(value);
            return true;
        });
    }

    public void invalidate() {
        revision++;
        events.transition(false, () -> {
            if (current == null) return false;
            current = null;
            return true;
        });
    }

    @Override public Optional<T> value() { return Optional.ofNullable(current); }
    @Override public Events<T> events() { return events; }
}
