// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.transform;

import com.sk89q.worldedit.util.Location;
import java.util.Objects;

public final class Transforms {
    private Transforms() {}

    /** Change the position while retaining the original extent and facing. */
    public static Location transform(Location location, Transform transform) {
        Objects.requireNonNull(location);
        Objects.requireNonNull(transform);
        var extent = location.getExtent();
        var point = transform.apply(location.toVector());
        return new Location(extent, point, location.getDirection());
    }
}
