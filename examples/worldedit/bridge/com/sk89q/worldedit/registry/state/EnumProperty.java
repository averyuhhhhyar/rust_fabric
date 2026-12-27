// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry.state;

import java.util.List;

public record EnumProperty(String name, List<String> values) implements Property<String> {
    @Override
    public String getValueFor(String input) {
        String value = input;
        if (values.contains(value)) return value;
        throw new IllegalArgumentException("Invalid value: " + input + ". Must be in " + values);
    }
}
