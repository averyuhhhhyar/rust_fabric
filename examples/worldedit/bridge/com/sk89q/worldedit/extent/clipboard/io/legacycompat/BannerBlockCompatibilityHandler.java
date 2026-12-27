// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.legacycompat;

import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.LegacyBlocks;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinIntTag;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinTagType;

public class BannerBlockCompatibilityHandler implements NBTCompatibilityHandler {
    private static final Property<Direction> FACING;
    private static final Property<Integer> ROTATION;

    static {
        Property<Direction> facing;
        Property<Integer> rotation;
        try {
            facing = BlockTypes.WHITE_WALL_BANNER.getProperty("facing");
            rotation = BlockTypes.WHITE_BANNER.getProperty("rotation");
        } catch (IllegalArgumentException | NullPointerException | ClassCastException unavailable) {
            facing = null;
            rotation = null;
        }
        FACING = facing;
        ROTATION = rotation;
    }

    @Override public BaseBlock updateNbt(BaseBlock block) {
        boolean wall = block.getBlockType() == BlockTypes.WHITE_WALL_BANNER;
        if (!wall && block.getBlockType() != BlockTypes.WHITE_BANNER) return block;
        var tag = block.getNbt();
        if (tag == null || !(tag.value().get("Base") instanceof LinIntTag base)) return block;
        String name = LegacyBlocks.material(1, base.value(), wall);
        if (name.isEmpty()) return block;
        var type = BlockTypes.get(name);
        if (type == null) return block;
        var state = type.getDefaultState();
        state = wall ? state.with(type.<Direction>getProperty("facing"), block.getState(FACING))
                : state.with(type.<Integer>getProperty("rotation"), block.getState(ROTATION));
        var fields = new LinkedHashMap<>(tag.value());
        fields.remove("Base");
        var patterns = tag.findListTag("Patterns", LinTagType.compoundTag());
        if (patterns != null) {
            var rows = new ArrayList<>(patterns.value());
            int[] colors = new int[rows.size()];
            for (int i = 0; i < rows.size(); i++) {
                if (rows.get(i).value().get("Color") instanceof LinIntTag dye) colors[i] = dye.value();
            }
            if (colors.length > 0) LegacyBlocks.colors(colors);
            for (int i = 0; i < rows.size(); i++) {
                var values = rows.get(i).value();
                if (!(values.get("Color") instanceof LinIntTag)) continue;
                var pattern = new LinkedHashMap<>(values);
                pattern.put("Color", LinIntTag.of(colors[i]));
                rows.set(i, LinCompoundTag.of(pattern));
            }
            fields.put("Patterns", LinListTag.of(LinTagType.compoundTag(), rows));
        }
        return state.toBaseBlock(LazyReference.computed(LinCompoundTag.of(fields)));
    }
}
