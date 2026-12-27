// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.legacycompat;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.world.entity.EntityType;
import org.enginehub.linbus.tree.LinCompoundTag;

@SuppressWarnings("deprecation")
public interface EntityNBTCompatibilityHandler {
    @Deprecated
    default boolean isAffectedEntity(EntityType type, CompoundTag tag) {
        var original = tag.toLinTag();
        return !original.equals(updateNbt(type, original));
    }

    @Deprecated
    default CompoundTag updateNBT(EntityType type, CompoundTag tag) {
        return new CompoundTag(updateNbt(type, tag.toLinTag()));
    }

    @NonAbstractForCompatibility(delegateName = "updateNBT", delegateParams = {EntityType.class, CompoundTag.class})
    default LinCompoundTag updateNbt(EntityType type, LinCompoundTag tag) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return updateNBT(type, new CompoundTag(tag)).toLinTag();
    }
}
