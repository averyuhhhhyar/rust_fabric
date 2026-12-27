// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.lifecycle;

import java.util.Optional;
import java.util.function.Function;

final class FlatMapLifecycled<T, U> implements Lifecycled<U> {
    private final LifecycledCallbackHandler<U> events = new LifecycledCallbackHandler<>(this);
    private final Lifecycled<T> upstream;
    private final Function<T, Lifecycled<U>> mapper;
    private volatile U current;
    private long revision;
    private Link<U> active;

    // Weak keys are cleaned asynchronously. An old branch can still notify us
    // before the next GC, so require the same subscription on every update.
    private static final class Link<U> {
        final FlatMapLifecycled<?, U> target;
        final Lifecycled<U> source;

        Link(FlatMapLifecycled<?, U> target, Lifecycled<U> source) {
            this.target = target;
            this.source = source;
        }

        void update(U next) {
            if (target.active == this) target.publish(next);
        }
    }

    FlatMapLifecycled(Lifecycled<T> upstream, Function<T, Lifecycled<U>> mapper) {
        this.upstream = upstream;
        this.mapper = mapper;
        upstream.events().onInvalidated(this, (target, source) -> {
            target.revision++;
            target.active = null;
            target.publish(null);
        });
        upstream.events().onNewValue(this, (target, source) -> target.connect());
    }

    private void connect() {
        long before = ++revision;
        var source = mapper.apply(upstream.valueOrThrow());
        // The mapper can synchronously reroute the upstream to a different branch.
        if (before != revision) return;
        var link = new Link<>(this, source);
        active = link;
        link.source.events().onInvalidated(link, (owner, value) -> owner.update(null));
        link.source.events().onNewValue(link, (owner, value) -> owner.update(value.valueOrThrow()));
    }

    private void publish(U next) {
        events.transition(next != null, () -> {
            if (current == next) return false;
            current = next;
            return true;
        });
    }

    @Override public Optional<U> value() { return Optional.ofNullable(current); }
    @Override public boolean isValid() { return current != null; }
    @Override public Events<U> events() { return events; }
}
