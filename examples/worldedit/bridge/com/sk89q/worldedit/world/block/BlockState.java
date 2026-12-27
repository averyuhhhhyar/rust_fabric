// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.block;

import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import java.util.Map;
import java.util.Objects;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Canonical state. The platform id is separate from the index within one type. */
public class BlockState implements BlockStateHolder<BlockState> {
    static {
        BlockStateIdAccess.setBlockStateInternalId(new BlockStateIdAccess.BlockStateInternalId() {
            @Override
            public int getInternalId(BlockState state) { return state.internalId; }

            @Override
            public void setInternalId(BlockState state, int id) { state.internalId = id; }
        });
    }

    private final BlockType type;
    private final Map<Property<?>, Object> values;
    private final int index;
    private final BaseBlock empty;
    private final LazyReference<String> text;
    private volatile int internalId = BlockStateIdAccess.invalidId();
    private Integer hash;

    BlockState(BlockType type, Map<Property<?>, Object> values, int index) {
        this.type = type;
        this.values = values;
        this.index = index;
        this.empty = new BaseBlock(this);
        this.text = LazyReference.from(BlockStateHolder.super::getAsString);
    }

    @Override
    public BlockType getBlockType() { return type; }

    @Override
    public <V> BlockState with(Property<V> property, V value) {
        if (index < 0) return this;
        Object old = values.get(property);
        if (Objects.equals(old, value)) return this;
        BlockTypeStateList states = type.getInternalStateList();
        int result = states.updateIndexOrInvalid(index, property, old, value);
        return result < 0 ? this : states.get(result);
    }

    @Override
    @SuppressWarnings("unchecked")
    public <V> V getState(Property<V> property) { return (V) values.get(property); }

    @Override
    public Map<Property<?>, Object> getStates() { return values; }

    @Override
    public boolean equalsFuzzy(BlockStateHolder<?> other) {
        if (this == other) return true;
        if (other == null || !type.equals(other.getBlockType())) return false;
        // A partial state constrains only the properties set on both sides.
        for (Property<?> property : values.keySet()) {
            Object left = getState(property);
            Object right = other.getState(property);
            if (left != null && right != null && !left.equals(right)) return false;
        }
        return true;
    }

    @Override
    public BlockState toImmutableState() { return this; }

    @Override
    public BaseBlock toBaseBlock() { return empty; }

    @Override
    public BaseBlock toBaseBlock(LazyReference<LinCompoundTag> data) {
        return data == null ? toBaseBlock() : new BaseBlock(this, data);
    }

    @Override
    public String getAsString() { return text.getValue(); }

    @Override
    public String toString() { return getAsString(); }

    @Override
    public boolean equals(Object other) { return other instanceof BlockState state && equalsFuzzy(state); }

    @Override
    public int hashCode() {
        if (hash == null) hash = Objects.hash(type, values);
        return hash;
    }
}
