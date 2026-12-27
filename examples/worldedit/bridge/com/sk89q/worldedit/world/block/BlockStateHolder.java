// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.block;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import java.util.Locale;
import java.util.Map;
import java.util.StringJoiner;
import org.enginehub.linbus.tree.LinCompoundTag;

public interface BlockStateHolder<B extends BlockStateHolder<B>> extends Pattern {
    BlockType getBlockType();
    <V> B with(Property<V> property, V value);
    <V> V getState(Property<V> property);
    Map<Property<?>, Object> getStates();
    boolean equalsFuzzy(BlockStateHolder<?> other);
    BlockState toImmutableState();
    BaseBlock toBaseBlock();

    @Deprecated
    default BaseBlock toBaseBlock(CompoundTag tag) {
        return toBaseBlock(tag == null ? null : LazyReference.from(tag::toLinTag));
    }

    @SuppressWarnings("deprecation")
    @NonAbstractForCompatibility(delegateName = "toBaseBlock", delegateParams = { CompoundTag.class })
    default BaseBlock toBaseBlock(LazyReference<LinCompoundTag> tag) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return toBaseBlock(tag == null ? null : new CompoundTag(tag.getValue()));
    }

    default BaseBlock toBaseBlock(LinCompoundTag tag) {
        return toBaseBlock(tag == null ? null : LazyReference.computed(tag));
    }

    @Override
    default BaseBlock applyBlock(BlockVector3 position) { return toBaseBlock(); }

    default String getAsString() {
        String id = getBlockType().id();
        if (getStates().isEmpty()) return id;
        var result = new StringJoiner(",", id + "[", "]");
        getStates().forEach((property, value) ->
            result.add(property.name() + "=" + value.toString().toLowerCase(Locale.ROOT)));
        return result.toString();
    }
}
