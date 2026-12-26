// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.eventbus;

import java.lang.reflect.InvocationTargetException;
import java.util.Objects;

public abstract class EventHandler implements Comparable<EventHandler> {
    public enum Priority { VERY_EARLY, EARLY, NORMAL, LATE, VERY_LATE }

    private final Priority priority;

    protected EventHandler(Priority priority) {
        this.priority = Objects.requireNonNull(priority);
    }

    public Priority getPriority() { return priority; }

    public abstract void dispatch(Object event) throws Exception;

    public final void handleEvent(Object event) throws InvocationTargetException {
        try {
            dispatch(event);
        } catch (Throwable cause) {
            throw new InvocationTargetException(cause);
        }
    }

    @Override public int compareTo(EventHandler other) {
        return getPriority().compareTo(other.getPriority());
    }

    @Override public abstract int hashCode();
    @Override public abstract boolean equals(Object other);
    @Override public String toString() { return "EventHandler{priority=" + priority + "}"; }
}
