// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry.state;

import java.util.List;

/** Legacy properties compare names only, including overrides of getName(). */
@Deprecated(forRemoval = true)
public abstract class AbstractProperty<T> implements Property<T> {
    private final String name;
    private final List<T> values;

    public AbstractProperty(String name, List<T> values) {
        this.values = values;
        this.name = name;
    }

    @Override
    public String name() { return name; }

    @Override
    public List<T> values() { return values; }

    @Override
    public int hashCode() { return name.hashCode(); }

    @Override
    @SuppressWarnings("deprecation")
    public boolean equals(Object other) {
        return other instanceof Property<?> property && getName().equals(property.getName());
    }

    @Override
    public String toString() { return getClass().getSimpleName() + "{name=" + name + "}"; }
}
