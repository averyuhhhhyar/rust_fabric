// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.Location;

public interface Locatable {
    Location getLocation();
    Extent getExtent();
    boolean setLocation(Location location);

    default Location getBlockLocation() {
        Location current = getLocation();
        return current.setPosition(current.toVector().floor());
    }

    default boolean trySetPosition(Vector3 position) {
        return setLocation(new Location(getExtent(), position));
    }

    @Deprecated
    default void setPosition(Vector3 position) {
        trySetPosition(position);
    }
}
