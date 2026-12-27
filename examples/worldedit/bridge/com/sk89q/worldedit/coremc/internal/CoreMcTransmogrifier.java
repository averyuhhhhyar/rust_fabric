// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.registry.state.BooleanProperty;
import com.sk89q.worldedit.registry.state.DirectionalProperty;
import com.sk89q.worldedit.registry.state.EnumProperty;
import com.sk89q.worldedit.registry.state.IntegerProperty;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import net.minecraft.util.StringRepresentable;
import net.minecraft.world.level.block.state.properties.Property;

/** Adapts state values. The Rust state layout selects the canonical holder. */
public final class CoreMcTransmogrifier {
    private final CoreMcPlatform platform;
    private final Map<Property<?>, com.sk89q.worldedit.registry.state.Property<?>> domains =
        new ConcurrentHashMap<>();

    public CoreMcTransmogrifier(CoreMcPlatform platform) { this.platform = platform; }

    public com.sk89q.worldedit.registry.state.Property<?> transmogToWorldEditProperty(Property<?> property) {
        var cached = domains.get(property);
        if (cached != null) return cached;
        // A modded property can call back into the platform while enumerating values.
        var created = adapt(property);
        var previous = domains.putIfAbsent(property, created);
        return previous != null ? previous : created;
    }

    private com.sk89q.worldedit.registry.state.Property<?> adapt(Property<?> key) {
        String name = key.getName();
        return switch (key) {
            case net.minecraft.world.level.block.state.properties.BooleanProperty p ->
                new BooleanProperty(name, List.copyOf(p.getPossibleValues()));
            case net.minecraft.world.level.block.state.properties.IntegerProperty p ->
                new IntegerProperty(name, List.copyOf(p.getPossibleValues()));
            case net.minecraft.world.level.block.state.properties.EnumProperty<?> p -> {
                if (isFacing(key)) {
                    yield new DirectionalProperty(name, key.getPossibleValues().stream()
                        .map(value -> platform.getAdapter().adaptEnumFacing((net.minecraft.core.Direction) value))
                        .toList());
                }
                yield new EnumProperty(name, p.getPossibleValues().stream()
                    .map(StringRepresentable::getSerializedName).toList());
            }
            default -> new CoreMcPropertyAdapter<>(key);
        };
    }

    private static boolean isFacing(Property<?> key) {
        return key.getValueClass() == net.minecraft.core.Direction.class;
    }

    public Map<com.sk89q.worldedit.registry.state.Property<?>, Object> transmogToWorldEditProperties(
            BlockType type, net.minecraft.world.level.block.state.BlockState source) {
        Map<com.sk89q.worldedit.registry.state.Property<?>, Object> values =
            new TreeMap<>(Comparator.comparing(com.sk89q.worldedit.registry.state.Property::name));
        for (var key : source.getProperties()) {
            Object value = source.getValue(key);
            if (key instanceof net.minecraft.world.level.block.state.properties.EnumProperty<?>) {
                value = isFacing(key) ? platform.getAdapter().adaptEnumFacing((net.minecraft.core.Direction) value)
                    : ((StringRepresentable) value).getSerializedName();
            }
            values.put(type.getProperty(key.getName()), value);
        }
        return values;
    }

    public BlockState transmogToWorldEdit(net.minecraft.world.level.block.state.BlockState source) {
        BlockType type = platform.getAdapter().fromNativeBlock(source.getBlock());
        return type.getState(transmogToWorldEditProperties(type, source));
    }

    public net.minecraft.world.level.block.state.BlockState transmogToMinecraft(BlockState source) {
        var block = platform.getAdapter().toNativeBlock(source.getBlockType());
        var state = block.defaultBlockState();
        for (var entry : source.getStates().entrySet()) {
            var key = block.getStateDefinition().getProperty(entry.getKey().name());
            state = update(state, key, entry.getValue());
        }
        return state;
    }

    private <T extends Comparable<T>> net.minecraft.world.level.block.state.BlockState update(
            net.minecraft.world.level.block.state.BlockState state, Property<T> key, Object value) {
        if (key instanceof net.minecraft.world.level.block.state.properties.EnumProperty<?>
                && !isFacing(key)) {
            return state.setValue(key, key.getValue((String) value).orElseThrow(() ->
                new IllegalStateException("Enum property " + key.getName() + " does not contain " + value)));
        }
        if (isFacing(key) && value instanceof Direction direction) {
            return state.setValue(key, key.getValueClass().cast(platform.getAdapter().adapt(direction)));
        }
        return state.setValue(key, key.getValueClass().cast(value));
    }
}
