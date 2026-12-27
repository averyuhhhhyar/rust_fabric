// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.legacycompat;

import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.LegacyBlocks;
import java.util.LinkedHashMap;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinIntTag;

public class BedBlockCompatibilityHandler implements NBTCompatibilityHandler {
    private static final Property<Direction> FACING;
    private static final Property<String> PART;

    static {
        Property<Direction> facing;
        Property<String> part;
        try {
            facing = BlockTypes.RED_BED.getProperty("facing");
            part = BlockTypes.RED_BED.getProperty("part");
        } catch (IllegalArgumentException | NullPointerException | ClassCastException unavailable) {
            facing = null;
            part = null;
        }
        FACING = facing;
        PART = part;
    }

    @Override public BaseBlock updateNbt(BaseBlock block) {
        if (block.getBlockType() != BlockTypes.RED_BED) return block;
        var tag = block.getNbt();
        if (tag == null || !(tag.value().get("color") instanceof LinIntTag color)) return block;
        String name = LegacyBlocks.material(0, color.value(), false);
        if (name.isEmpty()) return block;
        var type = BlockTypes.get(name);
        if (type == null) return block;
        var state = type.getDefaultState()
                .with(type.<Direction>getProperty("facing"), block.getState(FACING))
                .with(type.<Boolean>getProperty("occupied"), false)
                .with(type.<String>getProperty("part"), block.getState(PART));
        var fields = new LinkedHashMap<>(tag.value());
        fields.remove("color");
        return state.toBaseBlock(LazyReference.computed(LinCompoundTag.of(fields)));
    }
}
