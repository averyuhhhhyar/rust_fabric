// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry.state;

import java.util.List;

public record IntegerProperty(String name, List<Integer> values) implements Property<Integer> {
    @Override
    public Integer getValueFor(String input) {
        Integer value;
        try {
            value = Integer.valueOf(input);
        } catch (NumberFormatException invalid) {
            throw new IllegalArgumentException("Invalid int value: " + input + ". Not an int.");
        }
        if (values.contains(value)) return value;
        throw new IllegalArgumentException("Invalid int value: " + input + ". Must be in " + values);
    }
}
