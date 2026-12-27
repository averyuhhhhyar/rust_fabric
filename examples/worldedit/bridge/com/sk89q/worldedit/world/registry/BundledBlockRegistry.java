// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.Collections;
import java.util.Map;
import java.util.OptionalInt;

@Deprecated(forRemoval = true)
public class BundledBlockRegistry implements BlockRegistry {
    private static final class Data {
        static final Map<String, BundledRegistries.Entry> ENTRIES = BundledRegistries.load("blocks", true);
    }

    @Override
    public Component getRichName(BlockType type) {
        var entry = Data.ENTRIES.get(type.id());
        return entry == null
            ? TranslatableComponent.of(BundledRegistries.translationKey("block", type.id()))
            : TextComponent.of(entry.name());
    }

    @Deprecated
    @Override
    public String getName(BlockType type) {
        var entry = Data.ENTRIES.get(type.id());
        return entry == null ? null : entry.name();
    }

    @Override
    public BlockMaterial getMaterial(BlockType type) {
        var entry = Data.ENTRIES.get(type.id());
        return entry == null ? BundledRegistries.Material.DEFAULT : entry.block();
    }

    // Bundled data carries material information, not a platform state table.
    @Override
    public Map<String, ? extends Property<?>> getProperties(BlockType type) { return Collections.emptyMap(); }

    @Override
    public OptionalInt getInternalBlockStateId(BlockState state) { return OptionalInt.empty(); }
}
