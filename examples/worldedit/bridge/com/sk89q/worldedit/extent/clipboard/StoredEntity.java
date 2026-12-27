// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard;

import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.util.Location;
import java.util.Objects;

abstract class StoredEntity implements Entity {
    private final Location location;
    private final BaseEntity snapshot;

    StoredEntity(Location location, BaseEntity entity) {
        this.location = Objects.requireNonNull(location);
        this.snapshot = new BaseEntity(entity);
    }

    BaseEntity getEntity() { return snapshot; }
    @Override public BaseEntity getState() { return new BaseEntity(snapshot); }
    @Override public Location getLocation() { return location; }
    @Override public Extent getExtent() { return location.getExtent(); }
    @Override public boolean setLocation(Location location) {
        throw new IllegalArgumentException("StoredEntities are immutable");
    }
}
