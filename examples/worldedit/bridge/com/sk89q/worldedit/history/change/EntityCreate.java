// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.history.change;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.history.UndoContext;
import com.sk89q.worldedit.util.Location;
import java.util.Objects;

public class EntityCreate implements Change {
    private final Location location;
    private final BaseEntity state;
    private Entity current;

    public EntityCreate(Location location, BaseEntity state, Entity entity) {
        this.location = Objects.requireNonNull(location);
        this.state = Objects.requireNonNull(state);
        current = Objects.requireNonNull(entity);
    }

    @Override public void undo(UndoContext context) throws WorldEditException {
        if (current == null) return;
        current.remove();
        current = null;
    }

    @Override public void redo(UndoContext context) throws WorldEditException {
        current = context.getExtent().createEntity(location, state);
    }
}
