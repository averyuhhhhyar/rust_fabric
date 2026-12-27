// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.legacycompat;

import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.registry.LegacyMapper;
import dev.rustfabric.worldedit.LegacyBlocks;
import org.enginehub.linbus.tree.LinIntTag;
import org.enginehub.linbus.tree.LinStringTag;

public class FlowerPotCompatibilityHandler implements NBTCompatibilityHandler {
    @Override public BaseBlock updateNbt(BaseBlock block) {
        if (block.getBlockType() != BlockTypes.FLOWER_POT) return block;
        var tag = block.getNbt();
        if (tag == null || !(tag.value().get("Item") instanceof LinStringTag item)) return block;
        String key = item.value();
        if (key.isEmpty()) return BlockTypes.FLOWER_POT.getDefaultState().toBaseBlock();
        int id = LegacyBlocks.plant(key);
        if (id != 0 || !key.startsWith("minecraft:")) {
            int data = tag.value().get("Data") instanceof LinIntTag meta ? meta.value() : 0;
            var plant = LegacyMapper.getInstance().getBlockFromLegacy(id, data);
            if (plant == null) return block;
            key = plant.getBlockType().id();
        }
        var type = BlockTypes.get("minecraft:potted_" + key.substring("minecraft:".length()));
        return type == null ? block : type.getDefaultState().toBaseBlock();
    }
}
