// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.lifecycle;

import java.util.ArrayList;
import java.util.Map;
import java.util.WeakHashMap;
import java.util.function.BiConsumer;
import java.util.function.BooleanSupplier;

public class LifecycledCallbackHandler<T> implements Lifecycled.Events<T> {
    private final Lifecycled<T> source;
    private final Map<Object, BiConsumer<?, ? super Lifecycled<T>>> valid = new WeakHashMap<>();
    private final Map<Object, BiConsumer<?, ? super Lifecycled<T>>> invalid = new WeakHashMap<>();
    private volatile long generation;

    public LifecycledCallbackHandler(Lifecycled<T> source) { this.source = source; }

    @Override
    public <O> void onInvalidated(O owner, BiConsumer<O, ? super Lifecycled<T>> callback) {
        synchronized (this) {
            invalid.put(owner, callback);
            if (source.isValid()) return;
        }
        callback.accept(owner, source);
    }

    @Override
    public <O> void onNewValue(O owner, BiConsumer<O, ? super Lifecycled<T>> callback) {
        synchronized (this) {
            valid.put(owner, callback);
            if (!source.isValid()) return;
        }
        callback.accept(owner, source);
    }

    public void fireInvalidated() { transition(false, () -> true); }
    public void fireOnNewValue() { transition(true, () -> true); }

    // Commit the state and take its recipients in the same critical section.
    // Callback registration during a notification sees the new state exactly once.
    void transition(boolean available, BooleanSupplier update) {
        long version;
        ArrayList<Runnable> snapshot;
        synchronized (this) {
            if (!update.getAsBoolean()) return;
            version = ++generation;
            var recipients = available ? valid : invalid;
            if (recipients.isEmpty()) return;
            snapshot = new ArrayList<>(recipients.size());
            recipients.forEach((owner, callback) -> {
                if (owner == null) return;
                // Each callback is stored alongside its corresponding owner.
                @SuppressWarnings("unchecked")
                var handler = (BiConsumer<Object, ? super Lifecycled<T>>) callback;
                snapshot.add(() -> handler.accept(owner, source));
            });
        }
        for (var notify : snapshot) {
            if (version != generation) return;
            notify.run();
        }
    }
}
