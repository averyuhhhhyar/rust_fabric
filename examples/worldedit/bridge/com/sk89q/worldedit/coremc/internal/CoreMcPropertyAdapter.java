// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.registry.state.Property;
import java.util.List;

/** Preserve an unfamiliar mod property as its actual domain and parser. */
public final class CoreMcPropertyAdapter<T extends Comparable<T>> implements Property<T> {
    private final net.minecraft.world.level.block.state.properties.Property<T> nativeProperty;
    private final List<T> domain;

    public CoreMcPropertyAdapter(net.minecraft.world.level.block.state.properties.Property<T> property) {
        nativeProperty = property;
        domain = List.copyOf(property.getPossibleValues());
    }

    @Override public String name() { return nativeProperty.getName(); }

    @Override public List<T> values() { return domain; }

    @Override
    public T getValueFor(String text) {
        return nativeProperty.getValue(text).orElseThrow(
            () -> new IllegalArgumentException(name() + " has no value for " + text));
    }

    @Override public int hashCode() { return name().hashCode(); }

    @Override
    public boolean equals(Object other) {
        return other instanceof Property<?> property && name().equals(property.name());
    }
}
