// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.lifecycle;

import java.util.Optional;
import java.util.function.BiConsumer;
import java.util.function.Function;
import java.util.function.Predicate;

/** Values follow their producer's lifetime. Event registration is safe across threads. */
public interface Lifecycled<T> {
    interface Events<T> {
        // The callback must use its owner parameter instead of capturing the owner strongly.
        <O> void onNewValue(O owner, BiConsumer<O, ? super Lifecycled<T>> callback);
        <O> void onInvalidated(O owner, BiConsumer<O, ? super Lifecycled<T>> callback);
    }

    Optional<T> value();
    Events<T> events();
    default boolean isValid() { return value().isPresent(); }
    default T valueOrThrow() {
        return value().orElseThrow(() -> new IllegalStateException("Currently invalid"));
    }

    default <U> Lifecycled<U> map(Function<T, U> mapper) {
        return new MapLifecycled<>(this, mapper);
    }

    default Lifecycled<T> filter(Predicate<T> predicate) {
        return flatMap(value -> predicate.test(value)
            ? new ConstantLifecycled<>(value) : SimpleLifecycled.invalid());
    }

    default <U> Lifecycled<U> flatMap(Function<T, Lifecycled<U>> mapper) {
        return new FlatMapLifecycled<>(this, mapper);
    }
}
