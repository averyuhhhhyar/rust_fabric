// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.block;

import com.sk89q.worldedit.registry.state.Property;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;

/** A partial state matches unspecified properties and resolves them against the type default. */
public class FuzzyBlockState extends BlockState {
    FuzzyBlockState(BlockType type) { this(type, Collections.emptyMap()); }

    private FuzzyBlockState(BlockType type, Map<Property<?>, Object> values) {
        super(type, Collections.unmodifiableMap(values), -1);
    }

    @SuppressWarnings("unchecked")
    public BlockState getFullState() {
        BlockState state = getBlockType().getDefaultState();
        for (var entry : getStates().entrySet()) {
            state = state.with((Property<Object>) entry.getKey(), entry.getValue());
        }
        return state;
    }

    @Override
    public BlockState toImmutableState() { return getFullState(); }

    public static Builder builder() { return new Builder(); }

    public static class Builder {
        private BlockType type;
        private final Map<Property<?>, Object> properties = new HashMap<>();

        public Builder type(BlockType value) {
            type = Objects.requireNonNull(value);
            return this;
        }

        public Builder type(BlockState state) {
            type = state.getBlockType();
            return this;
        }

        public <V> Builder withProperty(Property<V> property, V value) {
            Objects.requireNonNull(property);
            Objects.requireNonNull(value);
            Objects.requireNonNull(type, "The type must be set before the properties!").getProperty(property.name());
            properties.put(property, value);
            return this;
        }

        public FuzzyBlockState build() {
            Objects.requireNonNull(type);
            return properties.isEmpty() ? type.getFuzzyMatcher() : new FuzzyBlockState(type, properties);
        }

        public Builder reset() {
            properties.clear();
            type = null;
            return this;
        }
    }
}
