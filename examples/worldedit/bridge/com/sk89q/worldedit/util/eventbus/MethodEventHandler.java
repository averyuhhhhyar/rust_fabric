// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.eventbus;

import java.lang.reflect.Method;
import java.util.Objects;

public class MethodEventHandler extends EventHandler {
    private final Object target;
    private final Method method;

    public MethodEventHandler(Priority priority, Object target, Method method) {
        super(priority);
        this.target = target;
        this.method = Objects.requireNonNull(method);
    }

    public Method getMethod() { return method; }

    @Override public void dispatch(Object event) throws Exception {
        method.invoke(target, event);
    }

    @Override public boolean equals(Object other) {
        return other instanceof MethodEventHandler handler
            && method.equals(handler.method) && Objects.equals(target, handler.target);
    }

    @Override public int hashCode() { return 31 * Objects.hashCode(target) + method.hashCode(); }
}
