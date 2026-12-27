// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;

/** Read dynamic tags from the command's world on the server thread. */
public final class RegistryEntries {
    private RegistryEntries() {}

    /** A missing tag has no header. A bound but empty tag has a header only. */
    public static String blockTag(ServerLevel level, String key) {
        var id = Identifier.tryParse(key);
        if (id == null) return "";
        var registry = level.registryAccess().lookupOrThrow(Registries.BLOCK);
        var tag = registry.get(net.minecraft.tags.TagKey.create(Registries.BLOCK, id));
        if (tag.isEmpty()) return "";
        var out = new StringBuilder("\n");
        tag.get().forEach(holder -> out.append(registry.getKey(holder.value())).append('\n'));
        return out.toString();
    }

    public static String keys(ServerLevel level, String name) {
        var access = level.registryAccess();
        var out = new StringBuilder();
        switch (name) {
            case "entity_type" -> access.lookupOrThrow(Registries.ENTITY_TYPE).keySet()
                .forEach(id -> out.append(id).append('\n'));
            case "biome_tag", "item_tag", "block_tag" -> {
                var registry = switch (name) {
                    case "biome_tag" -> access.lookupOrThrow(Registries.BIOME);
                    case "item_tag" -> access.lookupOrThrow(Registries.ITEM);
                    default -> access.lookupOrThrow(Registries.BLOCK);
                };
                registry.getTags().forEach(tag -> out.append(tag.key().location()).append('\n'));
            }
            default -> throw new IllegalArgumentException(name);
        }
        return out.toString();
    }

    /** Only fetch description keys for the requested page. */
    public static String descriptions(String ids) {
        var out = new StringBuilder();
        for (String id : ids.split("\n")) {
            var block = BuiltInRegistries.BLOCK.getOptional(Identifier.parse(id)).orElseThrow();
            out.append(block.getDescriptionId()).append('\n');
        }
        return out.toString();
    }
}
