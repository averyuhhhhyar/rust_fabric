// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.blocks;

import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.Collection;
import java.util.HashMap;
import java.util.Map;

public final class Blocks {
    private Blocks() {}

    public static <B extends BlockStateHolder<B>> boolean containsFuzzy(
            Collection<? extends BlockStateHolder<?>> candidates, B value) {
        for (var block : candidates) {
            if (block.equalsFuzzy(value)) return true;
        }
        return false;
    }

    @SuppressWarnings("unchecked")
    public static Map<Property<Object>, Object> resolveProperties(Map<String, String> states, BlockType type) {
        var result = new HashMap<Property<Object>, Object>();
        var declared = type.getPropertyMap();
        states.forEach((key, text) -> {
            var property = (Property<Object>) declared.get(key);
            if (property == null) return;
            try {
                Object parsed = property.getValueFor(text);
                if (parsed != null) result.put(property, parsed);
            } catch (IllegalArgumentException ignored) {
                // A general property mask can span types with different domains.
            }
        });
        return result;
    }
}
