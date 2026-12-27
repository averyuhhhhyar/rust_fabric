// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.event.platform;

import com.sk89q.worldedit.event.AbstractCancellable;
import com.sk89q.worldedit.extension.platform.Actor;
import java.util.Objects;

/** Internal WorldEdit dispatch signal. Cancellation marks handling, not authorization. */
public class CommandEvent extends AbstractCancellable {
    private final Actor actor;
    private final String arguments;

    public CommandEvent(Actor actor, String arguments) {
        this.actor = Objects.requireNonNull(actor);
        this.arguments = Objects.requireNonNull(arguments);
    }

    public Actor getActor() { return actor; }
    public String getArguments() { return arguments; }
}
