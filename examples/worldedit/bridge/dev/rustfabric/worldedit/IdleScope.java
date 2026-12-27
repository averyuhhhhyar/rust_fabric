// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.event.platform.SessionIdleEvent;
import com.sk89q.worldedit.util.eventbus.EventBus;
import java.util.function.BooleanSupplier;

/** A higher-priority listener may replace the player before the session listener runs.
 * Keep the connection check on its originating stack, never in the public event. */
public final class IdleScope {
    private record Delivery(SessionIdleEvent event, Thread owner, BooleanSupplier current) {}
    private static final ScopedValue<Delivery> CURRENT = ScopedValue.newInstance();

    private IdleScope() {}

    public static boolean post(EventBus bus, SessionIdleEvent event, BooleanSupplier current) {
        if (!current.getAsBoolean()) return false;
        var delivery = new Delivery(event, Thread.currentThread(), current);
        ScopedValue.where(CURRENT, delivery).run(() -> bus.post(event));
        return current.getAsBoolean();
    }

    public static boolean current(SessionIdleEvent event) {
        if (!CURRENT.isBound()) return true;
        var delivery = CURRENT.get();
        return delivery.event() != event
            || delivery.owner() == Thread.currentThread() && delivery.current().getAsBoolean();
    }
}
