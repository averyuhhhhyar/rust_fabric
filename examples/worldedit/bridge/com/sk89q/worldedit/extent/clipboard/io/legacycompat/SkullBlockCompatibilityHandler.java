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
import org.enginehub.linbus.tree.LinByteTag;
import org.enginehub.linbus.tree.LinCompoundTag;

public class SkullBlockCompatibilityHandler implements NBTCompatibilityHandler {
    private static final Property<Direction> FACING = facing();

    private static Property<Direction> facing() {
        try {
            return BlockTypes.SKELETON_WALL_SKULL.getProperty("facing");
        } catch (IllegalArgumentException | NullPointerException | ClassCastException unavailable) {
            return null;
        }
    }

    @Override public BaseBlock updateNbt(BaseBlock block) {
        boolean wall = block.getBlockType() == BlockTypes.SKELETON_WALL_SKULL;
        if (FACING == null || (!wall && block.getBlockType() != BlockTypes.SKELETON_SKULL)) return block;
        var tag = block.getNbt();
        if (tag == null || !(tag.value().get("SkullType") instanceof LinByteTag kind)) return block;
        String name = LegacyBlocks.material(2, kind.value(), wall);
        if (name.isEmpty()) return block;
        var type = BlockTypes.get(name);
        if (type == null) return block;
        var state = type.getDefaultState();
        if (wall) {
            state = state.with(type.<Direction>getProperty("facing"), block.getState(FACING));
        } else if (tag.value().get("Rot") instanceof LinByteTag rotation) {
            state = state.with(type.<Integer>getProperty("rotation"), rotation.value().intValue());
        }
        var result = new LinkedHashMap<>(tag.value());
        result.remove("SkullType");
        result.remove("Rot");
        return state.toBaseBlock(LazyReference.computed(LinCompoundTag.of(result)));
    }
}
