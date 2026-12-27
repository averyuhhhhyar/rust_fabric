// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.eventbus;

import com.google.common.collect.HashMultimap;
import com.google.common.collect.Multimap;
import com.google.common.collect.SetMultimap;
import java.lang.reflect.InvocationTargetException;
import java.util.List;
import java.util.Objects;

/** Registry writes invalidate the published snapshot. Posting never holds the
 * registry lock during planning, method invocation or nested dispatch. */
public final class EventBus {
    private static final System.Logger LOG = System.getLogger(EventBus.class.getName());

    private final SetMultimap<Class<?>, EventHandler> subscribers = HashMultimap.create();
    private volatile Routes routes;

    public void register(Object object) { subscribeAll(Subscribers.bind(object)); }
    public void unregister(Object object) { unsubscribeAll(Subscribers.bind(object)); }

    public void subscribe(Class<?> type, EventHandler handler) {
        synchronized (subscribers) {
            if (subscribers.put(Objects.requireNonNull(type), Objects.requireNonNull(handler))) routes = null;
        }
    }

    public void unsubscribe(Class<?> type, EventHandler handler) {
        synchronized (subscribers) {
            if (subscribers.remove(Objects.requireNonNull(type), Objects.requireNonNull(handler))) routes = null;
        }
    }

    public void subscribeAll(Multimap<Class<?>, EventHandler> handlers) {
        update(handlers, true);
    }

    public void unsubscribeAll(Multimap<Class<?>, EventHandler> handlers) {
        update(handlers, false);
    }

    private void update(Multimap<Class<?>, EventHandler> handlers, boolean add) {
        var entries = List.copyOf(handlers.entries());
        synchronized (subscribers) {
            boolean changed = false;
            try {
                for (var entry : entries) {
                    var type = Objects.requireNonNull(entry.getKey());
                    var handler = Objects.requireNonNull(entry.getValue());
                    changed |= add ? subscribers.put(type, handler) : subscribers.remove(type, handler);
                }
            } finally {
                if (changed) routes = null;
            }
        }
    }

    Routes snapshot() {
        Routes current = routes;
        if (current != null) return current;
        synchronized (subscribers) {
            if (routes == null) routes = new Routes(subscribers);
            return routes;
        }
    }

    public void post(Object event) {
        Objects.requireNonNull(event);
        for (var handler : snapshot().matching(event.getClass())) dispatch(handler, event);
    }

    static void dispatch(EventHandler handler, Object event) {
        try {
            handler.handleEvent(event);
        } catch (InvocationTargetException failure) {
            LOG.log(System.Logger.Level.ERROR, "Could not dispatch event: " + event
                + " to handler " + handler, failure);
        }
    }
}
