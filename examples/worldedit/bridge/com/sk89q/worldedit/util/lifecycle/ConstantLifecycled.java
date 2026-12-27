// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.lifecycle;

import java.util.Objects;
import java.util.Optional;
import java.util.function.BiConsumer;

public final class ConstantLifecycled<T> implements Lifecycled<T> {
    private final T value;
    public ConstantLifecycled(T value) { this.value = Objects.requireNonNull(value); }

    @Override public Optional<T> value() { return Optional.of(value); }

    @Override public Events<T> events() {
        return new Events<>() {
            @Override public <O> void onNewValue(O owner, BiConsumer<O, ? super Lifecycled<T>> callback) {
                callback.accept(owner, ConstantLifecycled.this);
            }
            @Override public <O> void onInvalidated(O owner, BiConsumer<O, ? super Lifecycled<T>> callback) {
                // A constant never loses its value.
            }
        };
    }
}
