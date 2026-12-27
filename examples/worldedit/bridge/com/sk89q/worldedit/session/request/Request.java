// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session.request;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.world.World;
import java.util.function.Consumer;

/** A nested request gets its own world and session for the duration of the callback. */
public final class Request {
    private static final ScopedValue<Request> CURRENT = ScopedValue.newInstance();

    private boolean valid = true;
    private LocalSession session;
    private EditSession editSession;
    private World world;

    private Request() {}

    public static Request request() { return CURRENT.get(); }
    public static void applyIfPresent(Consumer<Request> action) {
        if (CURRENT.isBound()) action.accept(request());
    }

    public static void runWithRequest(Runnable action) {
        Request request = new Request();
        try {
            ScopedValue.where(CURRENT, request).run(action);
        } finally {
            request.valid = false;
        }
    }

    @Deprecated(forRemoval = true)
    public static void reset() { request().valid = false; }

    public boolean isValid() { return valid; }
    public World getWorld() { return world; }
    public void setWorld(World world) { this.world = world; }
    public LocalSession getSession() { return session; }
    public void setSession(LocalSession session) { this.session = session; }
    public EditSession getEditSession() { return editSession; }
    public void setEditSession(EditSession editSession) { this.editSession = editSession; }
}
