// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry.state;

import java.util.List;

/** A typed domain of values for one named state dimension. */
public interface Property<T> {
    String name();
    List<T> values();
    T getValueFor(String value) throws IllegalArgumentException;

    @Deprecated
    default String getName() { return name(); }

    @Deprecated
    default List<T> getValues() { return values(); }
}
