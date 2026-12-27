// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.lifecycle;

import java.util.Objects;
import java.util.Optional;
import java.util.function.Function;

/** A mapped value is computed at most once per successful upstream generation. */
final class MapLifecycled<T, U> implements Lifecycled<U> {
    private final LifecycledCallbackHandler<U> events = new LifecycledCallbackHandler<>(this);
    private final Lifecycled<T> upstream;
    private final Function<T, U> mapper;
    private volatile boolean valid;
    private long revision;
    private U cached;

    MapLifecycled(Lifecycled<T> upstream, Function<T, U> mapper) {
        this.upstream = upstream;
        this.mapper = mapper;
        upstream.events().onInvalidated(this, (target, source) -> target.available(false));
        upstream.events().onNewValue(this, (target, source) -> target.available(true));
    }

    private void available(boolean next) {
        events.transition(next, () -> {
            // A nested reload can supersede an invalidation still in progress.
            if (!valid && !next) return false;
            cached = null;
            revision++;
            valid = next;
            return true;
        });
    }

    @Override public Optional<U> value() {
        if (valid && cached == null) {
            long before = revision;
            U mapped = Objects.requireNonNull(mapper.apply(upstream.valueOrThrow()), "Mapper cannot produce null");
            if (before != revision) {
                throw new IllegalStateException("Upstream changed during mapping");
            }
            cached = mapped;
        }
        return Optional.ofNullable(cached);
    }

    @Override public boolean isValid() { return valid; }
    @Override public Events<U> events() { return events; }
}
