// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.registry.state;

import com.sk89q.worldedit.util.Direction;
import java.util.Locale;
import java.util.List;

public record DirectionalProperty(String name, List<Direction> values) implements Property<Direction> {
    @Override
    public Direction getValueFor(String input) {
        Direction value = Direction.valueOf(input.toUpperCase(Locale.ROOT));
        if (values.contains(value)) return value;
        throw new IllegalArgumentException("Invalid direction value: " + input + ". Must be in " + values);
    }
}
