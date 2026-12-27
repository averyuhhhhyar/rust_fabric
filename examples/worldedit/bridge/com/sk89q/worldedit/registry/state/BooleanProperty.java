// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry.state;

import java.util.List;

public record BooleanProperty(String name, List<Boolean> values) implements Property<Boolean> {
    @Override
    public Boolean getValueFor(String input) {
        Boolean value = Boolean.parseBoolean(input);
        if (values.contains(value)) return value;
        throw new IllegalArgumentException("Invalid boolean value: " + input + ". Must be in " + values);
    }
}
