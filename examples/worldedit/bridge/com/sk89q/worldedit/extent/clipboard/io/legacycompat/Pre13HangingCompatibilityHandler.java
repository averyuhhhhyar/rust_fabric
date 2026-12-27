// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.legacycompat;

import com.sk89q.worldedit.internal.helper.MCDirections;
import com.sk89q.worldedit.world.entity.EntityType;
import java.util.LinkedHashMap;
import org.enginehub.linbus.tree.LinByteTag;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinNumberTag;

public class Pre13HangingCompatibilityHandler implements EntityNBTCompatibilityHandler {
    @Override public LinCompoundTag updateNbt(EntityType type, LinCompoundTag tag) {
        if (!type.id().startsWith("minecraft:")) return tag;
        var before = tag.value();
        int direction;
        if (before.get("Dir") instanceof LinNumberTag<?> old) {
            direction = MCDirections.fromLegacyHanging(old.value().byteValue());
        } else if (before.get("Direction") instanceof LinNumberTag<?> old) {
            direction = old.value().intValue();
        } else if (before.get("Facing") instanceof LinNumberTag<?> old) {
            direction = old.value().intValue();
        } else {
            return tag;
        }
        var values = new LinkedHashMap<>(before);
        int face = MCDirections.toHanging(MCDirections.fromPre13Hanging(direction));
        values.put("Facing", LinByteTag.of((byte) face));
        return LinCompoundTag.of(values);
    }
}
