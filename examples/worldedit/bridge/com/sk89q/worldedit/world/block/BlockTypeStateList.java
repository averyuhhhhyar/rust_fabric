// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.block;

import com.sk89q.worldedit.registry.state.Property;
import dev.rustfabric.worldedit.StateLayout;
import java.util.AbstractList;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.RandomAccess;

/** First property varies fastest. Keep Java values and canonical identities in this registry. */
final class BlockTypeStateList extends AbstractList<BlockState> implements RandomAccess {
    private record Axis(Property<?> property, List<?> domain, int stride) {}

    private final List<Axis> axes = new ArrayList<>();
    private final BlockState[] states;

    BlockTypeStateList(BlockType type) {
        int size = 1;
        for (Property<?> property : type.getProperties()) {
            var domain = List.copyOf(property.values());
            if (domain.isEmpty()) throw new java.util.NoSuchElementException();
            axes.add(new Axis(property, domain, size));
            size = StateLayout.extend(size, domain.size());
            if (size < 0) throw new ArithmeticException("integer overflow");
        }
        states = new BlockState[size];
        if (axes.isEmpty()) {
            states[0] = new BlockState(type, Collections.emptyMap(), 0);
            return;
        }
        for (int i = 0; i < size; i++) {
            var values = new LinkedHashMap<Property<?>, Object>(axes.size());
            for (Axis axis : axes) {
                int digit = i / axis.stride % axis.domain.size();
                values.put(axis.property, axis.domain.get(digit));
            }
            states[i] = new BlockState(type, Collections.unmodifiableMap(values), i);
        }
    }

    @Override
    public int size() { return states.length; }

    @Override
    public BlockState get(int index) { return states[index]; }

    int calculateIndex(Map<Property<?>, ?> state) {
        if (state.size() != axes.size()) throw mismatch(state);
        int index = 0;
        for (Axis axis : axes) {
            Object value = state.get(axis.property);
            if (value == null) {
                if (!state.containsKey(axis.property)) throw mismatch(state);
                throw new IllegalArgumentException("Null value for property " + axis.property.name());
            }
            int digit = axis.domain.indexOf(value);
            if (digit < 0) {
                throw new IllegalArgumentException("Invalid value for property " + axis.property.name() + ": " + value);
            }
            index += digit * axis.stride;
        }
        return index;
    }

    private IllegalArgumentException mismatch(Map<Property<?>, ?> state) {
        if (axes.isEmpty()) return new IllegalArgumentException("No properties expected for singleton state");
        var missing = new HashSet<Property<?>>();
        var extra = new HashSet<Property<?>>();
        for (Axis axis : axes) if (!state.containsKey(axis.property)) missing.add(axis.property);
        for (Property<?> p : state.keySet()) if (axes.stream().noneMatch(a -> a.property == p)) extra.add(p);
        String message = "State has incorrect number of properties.";
        if (!missing.isEmpty()) message += " Missing properties: " + missing + ".";
        if (!extra.isEmpty()) message += " Extra properties: " + extra + ".";
        return new IllegalArgumentException(message);
    }

    int updateIndexOrInvalid(int index, Property<?> property, Object before, Object after) {
        if (index < 0 || index >= size() || before == null || after == null) return -1;
        for (Axis axis : axes) {
            if (axis.property == property) {
                return StateLayout.replace(index, axis.stride, axis.domain.indexOf(before), axis.domain.indexOf(after));
            }
        }
        return -1;
    }
}
