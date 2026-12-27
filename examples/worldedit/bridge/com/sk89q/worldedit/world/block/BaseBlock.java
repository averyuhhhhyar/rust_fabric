// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.block;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.blocks.TileEntityBlock;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import java.util.Map;
import java.util.Objects;
import org.enginehub.linbus.format.snbt.LinStringIO;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinTagType;

/** A state plus optional block-entity data. State changes share the lazy NBT reference. */
public class BaseBlock implements BlockStateHolder<BaseBlock>, TileEntityBlock {
    private final BlockState state;
    private final LazyReference<LinCompoundTag> data;

    protected BaseBlock(BlockState state) {
        this.state = state;
        this.data = null;
    }

    @Deprecated
    protected BaseBlock(BlockState state, CompoundTag data) {
        this(state, LazyReference.from(Objects.requireNonNull(data)::toLinTag));
    }

    protected BaseBlock(BlockState state, LazyReference<LinCompoundTag> data) {
        this.state = state;
        this.data = Objects.requireNonNull(data);
    }

    @Override
    public BlockType getBlockType() { return state.getBlockType(); }

    @Override
    public <V> BaseBlock with(Property<V> property, V value) {
        return state.with(property, value).toBaseBlock(getNbtReference());
    }

    @Override
    public <V> V getState(Property<V> property) { return state.getState(property); }

    @Override
    public Map<Property<?>, Object> getStates() { return state.getStates(); }

    @Override
    public String getNbtId() {
        if (data == null) return "";
        var id = data.getValue().findTag("id", LinTagType.stringTag());
        return id == null ? "" : id.value();
    }

    @Override
    public LazyReference<LinCompoundTag> getNbtReference() { return data; }

    @Override
    public void setNbtReference(LazyReference<LinCompoundTag> value) {
        throw new UnsupportedOperationException("This class is immutable.");
    }

    @Override
    public boolean equals(Object other) {
        if (other instanceof BaseBlock block) {
            return state.equalsFuzzy(block.state) && Objects.equals(getNbt(), block.getNbt());
        }
        return data == null && other instanceof BlockStateHolder<?> holder
            && Objects.equals(toImmutableState(), holder.toImmutableState());
    }

    @Override
    public int hashCode() {
        return (toImmutableState().hashCode() << 3) + Objects.hashCode(getNbt());
    }

    @Override
    public boolean equalsFuzzy(BlockStateHolder<?> other) { return state.equalsFuzzy(other); }

    @Override
    public BlockState toImmutableState() { return state; }

    @Override
    public BaseBlock toBaseBlock() { return this; }

    @Override
    public BaseBlock toBaseBlock(LazyReference<LinCompoundTag> replacement) {
        if (replacement == null) return state.toBaseBlock();
        return replacement == data ? this : new BaseBlock(state, replacement);
    }

    @Override
    public String getAsString() {
        return state.getAsString() + (data == null ? "" : LinStringIO.writeToString(data.getValue()));
    }

    @Override
    public String toString() { return getAsString(); }
}
