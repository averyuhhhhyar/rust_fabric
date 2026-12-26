// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;

/** Resolve a page of registry IDs in one game-thread call. */
public final class ItemDescriptions {
    private ItemDescriptions() {}

    public static String keys(String ids) {
        StringBuilder result = new StringBuilder();
        for (String id : ids.split("\n")) {
            var item = BuiltInRegistries.ITEM.getOptional(Identifier.parse(id)).orElseThrow();
            result.append(item.getDescriptionId()).append('\n');
        }
        return result.toString();
    }
}
