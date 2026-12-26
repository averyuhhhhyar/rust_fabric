// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.eventbus;

import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodType;
import java.util.Objects;

public class MethodHandleEventHandler extends EventHandler {
    private final Object target;
    private final MethodHandle call;
    private final String name;

    protected MethodHandleEventHandler(Priority priority, Object target, MethodHandle method, String name) {
        super(priority);
        this.target = target;
        this.name = name;
        call = method.bindTo(target).asType(MethodType.methodType(void.class, Object.class));
    }

    @Override public void dispatch(Object event) throws Exception {
        try {
            call.invokeExact(event);
        } catch (Exception | Error failure) {
            throw failure;
        } catch (Throwable cause) {
            throw new Exception(cause);
        }
    }

    // An overload for a different event lives in that type's own registry bucket.
    @Override public boolean equals(Object other) {
        return other instanceof MethodHandleEventHandler handler
            && name.equals(handler.name) && Objects.equals(target, handler.target);
    }

    @Override public int hashCode() { return Objects.hash(name, target); }
}
