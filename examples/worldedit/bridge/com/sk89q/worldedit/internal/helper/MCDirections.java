// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.helper;

import com.sk89q.worldedit.util.Direction;
import java.util.List;
import java.util.Objects;

/** Vanilla facing tags and the sixteen horizontal sign rotations. */
public final class MCDirections {
    private static final List<Direction> FACES = List.of(
        Direction.DOWN, Direction.UP, Direction.NORTH, Direction.SOUTH, Direction.WEST, Direction.EAST);
    private static final List<Direction> HORIZONTAL = List.of(
        Direction.SOUTH, Direction.WEST, Direction.NORTH, Direction.EAST);

    private MCDirections() {}

    public static Direction fromHanging(int value) {
        return value < 0 || value >= FACES.size() ? Direction.DOWN : FACES.get(value);
    }

    public static int toHanging(Direction direction) {
        return Math.max(0, FACES.indexOf(Objects.requireNonNull(direction)));
    }

    public static Direction fromPre13Hanging(int value) { return fromHorizontalHanging(value); }

    public static Direction fromHorizontalHanging(int value) {
        return value < 0 || value >= HORIZONTAL.size() ? Direction.NORTH : HORIZONTAL.get(value);
    }

    public static int toHorizontalHanging(Direction direction) {
        return Math.max(0, HORIZONTAL.indexOf(Objects.requireNonNull(direction)));
    }

    public static int fromLegacyHanging(byte value) {
        return value >= 0 && value <= 2 ? 2 - value : 3;
    }

    public static Direction fromRotation(int value) {
        return Direction.fromRotationIndex(value).orElse(Direction.NORTH);
    }

    public static int toRotation(Direction direction) { return direction.toRotationIndex().orElse(0); }
}
