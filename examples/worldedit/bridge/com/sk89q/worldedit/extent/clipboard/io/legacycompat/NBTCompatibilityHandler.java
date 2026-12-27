// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.legacycompat;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.Tag;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.HashMap;
import java.util.Map;

@SuppressWarnings("deprecation")
public interface NBTCompatibilityHandler {
    @Deprecated
    default <B extends BlockStateHolder<B>> boolean isAffectedBlock(B block) {
        var original = block.toBaseBlock();
        return original != updateNbt(original);
    }

    @Deprecated
    default <B extends BlockStateHolder<B>> BlockStateHolder<?> updateNBT(B block, Map<String, Tag<?, ?>> data) {
        var input = block.toBaseBlock(LazyReference.from(() -> new CompoundTag(data).toLinTag()));
        var changed = updateNbt(input);
        var result = changed.getNbtData();
        data.clear();
        if (result != null) data.putAll(result.getValue());
        return changed;
    }

    @NonAbstractForCompatibility(delegateName = "updateNBT", delegateParams = {BlockStateHolder.class, Map.class})
    default BaseBlock updateNbt(BaseBlock block) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        if (!isAffectedBlock(block) || block.getNbt() == null) return block;
        var fields = new HashMap<>(new CompoundTag(block.getNbt()).getValue());
        var result = updateNBT(block, fields);
        return result.toBaseBlock(LazyReference.from(() -> new CompoundTag(fields).toLinTag()));
    }
}
