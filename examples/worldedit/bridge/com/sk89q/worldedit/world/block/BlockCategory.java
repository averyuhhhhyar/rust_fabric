// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.block;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.registry.Category;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;

public class BlockCategory extends Category<BlockType> implements Keyed {
    public static final NamespacedRegistry<BlockCategory> REGISTRY =
        new NamespacedRegistry<>("block tag", "block_tag", "minecraft", true);

    public BlockCategory(String id) {
        super(id, () -> WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS)
            .getRegistries().getBlockCategoryRegistry().getCategorisedByName(id));
    }

    public <B extends BlockStateHolder<B>> boolean contains(B holder) {
        return contains(holder.getBlockType());
    }
}
