// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;

import java.nio.ByteBuffer;

/** Read dynamic tags from the command's world on the server thread. */
public final class RegistryEntries {
    private RegistryEntries() {}

    /** Use the same reloadable set as the typed block parser. */
    public static boolean disallowed(int sample) {
        var state = Block.stateById(sample);
        if (Block.getId(state) != sample) throw new IllegalArgumentException("Unknown block state.");
        var id = BuiltInRegistries.BLOCK.getKey(state.getBlock());
        return com.sk89q.worldedit.WorldEdit.getInstance().getConfiguration().disallowedBlocks.contains(id.toString());
    }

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

    /**
     * Resolve a tag or fuzzy BlockState against the live registry in one visit.
     * Each network-order int is one selectable raw state ID. A negative sentinel
     * distinguishes an unknown tag from a bound empty tag. Null means too large.
     */
    public static byte[] patternStates(ServerLevel level, String tag, boolean everyState, int sample,
            String fixed, int limit) {
        if (limit < 1 || limit > 65_536) return null;
        if (sample >= 0) {
            var state = Block.stateById(sample);
            if (Block.getId(state) != sample) return null;
            var definition = state.getBlock().getStateDefinition();
            var states = definition.getPossibleStates();
            var required = new java.util.ArrayList<net.minecraft.world.level.block.state.properties.Property<?>>();
            if (!fixed.isEmpty()) {
                for (var name : fixed.split(",")) {
                    var property = definition.getProperty(name);
                    if (property == null) return null;
                    required.add(property);
                }
            }
            var result = ByteBuffer.allocate(Math.min(limit, states.size()) * Integer.BYTES);
            next: for (var choice : states) {
                for (var property : required) {
                    if (!choice.getValue(property).equals(state.getValue(property))) continue next;
                }
                if (!result.hasRemaining()) return null;
                result.putInt(Block.getId(choice));
            }
            return result.hasRemaining() ? java.util.Arrays.copyOf(result.array(), result.position()) : result.array();
        }

        var id = Identifier.tryParse(tag);
        var registry = level.registryAccess().lookupOrThrow(Registries.BLOCK);
        var blocks = id == null ? null : registry.get(net.minecraft.tags.TagKey.create(Registries.BLOCK, id)).orElse(null);
        if (blocks == null) return ByteBuffer.allocate(Integer.BYTES).putInt(-1).array();
        int count = 0;
        for (var holder : blocks) {
            int n = everyState ? holder.value().getStateDefinition().getPossibleStates().size() : 1;
            if (n > limit - count) return null;
            count += n;
        }
        var result = ByteBuffer.allocate(count * Integer.BYTES);
        for (var holder : blocks) {
            var block = holder.value();
            if (everyState) {
                for (var state : block.getStateDefinition().getPossibleStates()) result.putInt(Block.getId(state));
            } else {
                result.putInt(Block.getId(block.defaultBlockState()));
            }
        }
        return result.array();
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
