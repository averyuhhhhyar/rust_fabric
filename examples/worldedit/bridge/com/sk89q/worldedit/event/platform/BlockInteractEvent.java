// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.event.platform;

import com.sk89q.worldedit.event.Cancellable;
import com.sk89q.worldedit.event.Event;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import java.util.Objects;

public class BlockInteractEvent extends Event implements Cancellable {
    private final Actor cause;
    private final Location location;
    private final Direction face;
    private final Interaction type;
    private boolean cancelled;

    @Deprecated
    public BlockInteractEvent(Actor cause, Location location, Interaction type) {
        this(cause, location, null, type);
    }

    public BlockInteractEvent(Actor cause, Location location, Direction face, Interaction type) {
        this.cause = Objects.requireNonNull(cause);
        this.location = Objects.requireNonNull(location);
        this.type = Objects.requireNonNull(type);
        this.face = face;
    }

    public Actor getCause() { return cause; }
    public Location getLocation() { return location; }
    public Direction getFace() { return face; }
    public Interaction getType() { return type; }
    @Override public boolean isCancelled() { return cancelled; }
    @Override public void setCancelled(boolean value) { cancelled = value; }
}
