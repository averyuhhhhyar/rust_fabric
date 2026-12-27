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

@SuppressWarnings("removal")
@Deprecated(forRemoval = true)
public class BundledBlockRegistry implements BlockRegistry {
    @Override
    public Component getRichName(BlockType type) {
        var entry = BundledBlockData.getInstance().findById(type.id());
        return entry == null
            ? TranslatableComponent.of(BundledRegistries.translationKey("block", type.id()))
            : TextComponent.of(entry.localizedName);
    }

    @Deprecated
    @Override
    public String getName(BlockType type) {
        var entry = BundledBlockData.getInstance().findById(type.id());
        return entry == null ? null : entry.localizedName;
    }

    @Override
    public BlockMaterial getMaterial(BlockType type) {
        return new PassthroughBlockMaterial(BundledBlockData.getInstance().getMaterialById(type.id()));
    }

    // Bundled data carries material information, not a platform state table.
    @Override
    public Map<String, ? extends Property<?>> getProperties(BlockType type) { return Collections.emptyMap(); }

    @Override
    public OptionalInt getInternalBlockStateId(BlockState state) { return OptionalInt.empty(); }
}
