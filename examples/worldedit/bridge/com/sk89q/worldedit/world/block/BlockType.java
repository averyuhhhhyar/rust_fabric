// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.block;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.registry.NamespacedRegistry;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.item.ItemTypes;
import com.sk89q.worldedit.world.registry.BlockMaterial;
import com.sk89q.worldedit.world.registry.BlockRegistry;
import com.sk89q.worldedit.world.registry.LegacyMapper;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.Function;

/** Each platform type owns one lazily bound set of canonical states. */
public class BlockType implements Keyed {
    public static final NamespacedRegistry<BlockType> REGISTRY =
        new NamespacedRegistry<>("block type", "block_type", "minecraft", true);

    private final String id;
    private final LazyReference<BlockState> initial;
    @SuppressWarnings("this-escape")
    private final LazyReference<FuzzyBlockState> fuzzy = LazyReference.from(() -> new FuzzyBlockState(this));
    @SuppressWarnings("this-escape")
    private final LazyReference<Map<String, ? extends Property<?>>> properties = LazyReference.from(() ->
        Collections.unmodifiableMap(new TreeMap<>(registry().getProperties(this))));
    @SuppressWarnings("this-escape")
    private final LazyReference<BlockTypeStateList> states = LazyReference.from(() -> new BlockTypeStateList(this));
    @SuppressWarnings("this-escape")
    private final LazyReference<BlockMaterial> material = LazyReference.from(() -> registry().getMaterial(this));
    @SuppressWarnings({"this-escape", "deprecation"})
    private final LazyReference<String> name = LazyReference.from(() -> registry().getName(this));
    @SuppressWarnings("this-escape")
    private final LazyReference<int[]> legacy = LazyReference.from(() ->
        LegacyMapper.getInstance().getLegacyFromBlock(getDefaultState()));

    public BlockType(String id) { this(id, null); }

    @SuppressWarnings("this-escape")
    public BlockType(String id, Function<BlockState, BlockState> defaults) {
        this.id = id.contains(":") ? id : "minecraft:" + id;
        this.initial = LazyReference.from(() -> {
            BlockState first = getInternalStateList().getFirst();
            return defaults == null ? first : defaults.apply(first);
        });
    }

    private static BlockRegistry registry() {
        return WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS)
            .getRegistries().getBlockRegistry();
    }

    @Override
    public String id() { return id; }

    public Component getRichName() { return registry().getRichName(this); }

    @Deprecated
    public String getName() {
        String text = name.getValue();
        return text == null || text.isEmpty() ? id() : text;
    }

    public Map<String, ? extends Property<?>> getPropertyMap() { return properties.getValue(); }

    public List<? extends Property<?>> getProperties() { return List.copyOf(getPropertyMap().values()); }

    @SuppressWarnings("unchecked")
    public <V> Property<V> getProperty(String key) {
        Property<?> property = getPropertyMap().get(key);
        if (property == null) throw new IllegalArgumentException(this + " has no property named " + key);
        return (Property<V>) property;
    }

    BlockTypeStateList getInternalStateList() { return states.getValue(); }

    public BlockState getDefaultState() { return initial.getValue(); }

    public FuzzyBlockState getFuzzyMatcher() { return fuzzy.getValue(); }

    public List<BlockState> getAllStates() { return getInternalStateList(); }

    public BlockState getState(Map<Property<?>, Object> key) {
        BlockTypeStateList all = getInternalStateList();
        return all.get(all.calculateIndex(key));
    }

    public boolean hasItemType() { return getItemType() != null; }

    public ItemType getItemType() { return ItemTypes.get(id); }

    public BlockMaterial getMaterial() { return material.getValue(); }

    @Deprecated
    public int getLegacyId() { return legacy.getValue() == null ? 0 : legacy.getValue()[0]; }

    @Deprecated
    public int getLegacyData() { return legacy.getValue() == null ? 0 : legacy.getValue()[1]; }

    @Override
    public String toString() { return id(); }

    @Override
    public int hashCode() { return id.hashCode(); }

    @Override
    public boolean equals(Object other) { return other instanceof BlockType block && id.equals(block.id); }
}
