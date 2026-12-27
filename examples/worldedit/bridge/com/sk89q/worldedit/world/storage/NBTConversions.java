// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.storage;

import com.sk89q.jnbt.ListTag;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.util.Location;
import java.util.Objects;
import org.enginehub.linbus.tree.LinDoubleTag;
import org.enginehub.linbus.tree.LinFloatTag;
import org.enginehub.linbus.tree.LinListTag;

public final class NBTConversions {
    private NBTConversions() {}

    @Deprecated
    public static Location toLocation(Extent extent, ListTag<?, ?> position, ListTag<?, ?> rotation) {
        Objects.requireNonNull(extent);
        Objects.requireNonNull(position);
        Objects.requireNonNull(rotation);
        return new Location(extent, position.asDouble(0), position.asDouble(1), position.asDouble(2),
            rotation.getFloat(0), rotation.getFloat(1));
    }

    public static Location toLocation(Extent extent, LinListTag<LinDoubleTag> position, LinListTag<LinFloatTag> rotation) {
        var xyz = position.value();
        var angles = rotation.value();
        return new Location(extent,
            xyz.isEmpty() ? 0 : xyz.get(0).value(),
            xyz.size() < 2 ? 0 : xyz.get(1).value(),
            xyz.size() < 3 ? 0 : xyz.get(2).value(),
            angles.isEmpty() ? 0 : angles.get(0).value(),
            angles.size() < 2 ? 0 : angles.get(1).value());
    }
}
