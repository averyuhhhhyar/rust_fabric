// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.eventbus;

import com.google.common.collect.HashMultimap;
import com.google.common.collect.Multimap;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.util.ArrayList;
import java.util.List;

/** Metadata follows the subscriber class loader. Bound targets live only in registrations. */
final class Subscribers {
    private Subscribers() {}

    private record Method(Class<?> type, EventHandler.Priority priority, String name, MethodHandle handle) {}

    private static final ClassValue<List<Method>> METHODS = new ClassValue<>() {
        @Override protected List<Method> computeValue(Class<?> type) {
            var methods = new ArrayList<Method>();
            for (Class<?> parent = type; parent != null; parent = parent.getSuperclass()) {
                for (var method : parent.getMethods()) {
                    var annotation = method.getAnnotation(Subscribe.class);
                    if (annotation == null) continue;
                    if (method.getParameterCount() != 1) {
                        throw new IllegalArgumentException("Method " + method
                            + " has @Subscribe annotation, but requires " + method.getParameterCount()
                            + " arguments. Event handler methods must require a single argument.");
                    }
                    try {
                        // Public methods may be declared on a non-public listener class.
                        method.trySetAccessible();
                        var call = MethodHandles.lookup().unreflect(method);
                        methods.add(new Method(method.getParameterTypes()[0], annotation.priority(),
                            method.getName(), call));
                    } catch (IllegalAccessException failure) {
                        throw new IllegalArgumentException("Method " + method + " failed to unreflect.", failure);
                    }
                }
            }
            return List.copyOf(methods);
        }
    };

    static Multimap<Class<?>, EventHandler> bind(Object target) {
        var result = HashMultimap.<Class<?>, EventHandler>create();
        for (var method : METHODS.get(target.getClass())) {
            result.put(method.type(), new MethodHandleEventHandler(method.priority(), target,
                method.handle(), method.name()));
        }
        return result;
    }
}
