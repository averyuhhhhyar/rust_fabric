// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.Map;
import java.util.OptionalInt;

public interface BlockRegistry {
    Component getRichName(BlockType type);
    BlockMaterial getMaterial(BlockType type);
    Map<String, ? extends Property<?>> getProperties(BlockType type);
    OptionalInt getInternalBlockStateId(BlockState state);

    @Deprecated
    default String getName(BlockType type) { return getRichName(type).toString(); }
}
