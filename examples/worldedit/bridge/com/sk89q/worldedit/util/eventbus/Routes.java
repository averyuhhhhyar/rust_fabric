// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.eventbus;

import com.google.common.collect.MapMaker;
import com.google.common.collect.SetMultimap;
import dev.rustfabric.worldedit.EventDispatch;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.concurrent.ConcurrentMap;

/** A registration snapshot owns Java callbacks and caches each concrete event's route. */
final class Routes {
    private final Map<Class<?>, EventHandler[]> buckets = new HashMap<>();
    private final ConcurrentMap<Class<?>, Route> cache = new MapMaker().weakKeys().makeMap();

    Routes(SetMultimap<Class<?>, EventHandler> subscribers) {
        subscribers.asMap().forEach((type, handlers) ->
            buckets.put(type, handlers.toArray(EventHandler[]::new)));
    }

    EventHandler[] matching(Class<?> event) {
        var route = cache.get(event);
        if (route == null) {
            var built = plan(event);
            var previous = cache.putIfAbsent(event, built);
            route = previous == null ? built : previous;
        }
        return route.ordered();
    }

    // Ties follow WorldEdit's HashSet iteration after breadth-first discovery.
    // An array implements Cloneable and Serializable but has only Object as superclass.
    private static HashSet<Class<?>> hierarchy(Class<?> event) {
        var pending = new ArrayDeque<Class<?>>();
        var types = new HashSet<Class<?>>();
        pending.add(event);
        while (!pending.isEmpty()) {
            var type = pending.removeFirst();
            if (!types.add(type)) continue;
            var parent = type.getSuperclass();
            if (parent != null) pending.addLast(parent);
            Collections.addAll(pending, type.getInterfaces());
        }
        return types;
    }

    private Route plan(Class<?> event) {
        var groups = new ArrayList<EventHandler[]>();
        int size = 0;
        for (var type : hierarchy(event)) {
            var bucket = buckets.get(type);
            if (bucket == null) continue;
            groups.add(bucket);
            size += bucket.length;
        }
        var handlers = new EventHandler[size];
        var counts = new int[groups.size()];
        int offset = 0;
        for (int i = 0; i < groups.size(); i++) {
            var bucket = groups.get(i);
            counts[i] = bucket.length;
            System.arraycopy(bucket, 0, handlers, offset, bucket.length);
            offset += bucket.length;
        }
        if (size < 2) return new Route(handlers, false);

        var priorities = new byte[size];
        for (int i = 0; i < size; i++) {
            var type = handlers[i].getClass();
            if (type != MethodHandleEventHandler.class && type != MethodEventHandler.class) {
                return new Route(handlers, true);
            }
            priorities[i] = (byte) handlers[i].getPriority().ordinal();
        }
        var slots = new int[size];
        if (!EventDispatch.order(counts, priorities, slots)) {
            throw new IllegalStateException("Invalid WorldEdit event subscriptions");
        }
        var sorted = new EventHandler[size];
        for (int i = 0; i < size; i++) sorted[i] = handlers[slots[i]];
        return new Route(sorted, false);
    }

    private record Route(EventHandler[] handlers, boolean customOrdering) {
        EventHandler[] ordered() {
            // Subclasses may override compareTo or change their priority between posts.
            if (!customOrdering) return handlers;
            var copy = handlers.clone();
            Arrays.sort(copy);
            return copy;
        }
    }
}
