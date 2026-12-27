// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import dev.rustfabric.worldedit.DirectionValues;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.OptionalInt;

public enum Direction {
    NORTH(Flag.CARDINAL), EAST(Flag.CARDINAL), SOUTH(Flag.CARDINAL), WEST(Flag.CARDINAL),
    UP(Flag.UPRIGHT), DOWN(Flag.UPRIGHT),
    NORTHEAST(Flag.ORDINAL), NORTHWEST(Flag.ORDINAL),
    SOUTHEAST(Flag.ORDINAL), SOUTHWEST(Flag.ORDINAL),
    WEST_NORTHWEST(Flag.SECONDARY_ORDINAL), WEST_SOUTHWEST(Flag.SECONDARY_ORDINAL),
    NORTH_NORTHWEST(Flag.SECONDARY_ORDINAL), NORTH_NORTHEAST(Flag.SECONDARY_ORDINAL),
    EAST_NORTHEAST(Flag.SECONDARY_ORDINAL), EAST_SOUTHEAST(Flag.SECONDARY_ORDINAL),
    SOUTH_SOUTHEAST(Flag.SECONDARY_ORDINAL), SOUTH_SOUTHWEST(Flag.SECONDARY_ORDINAL);

    private final int flags;
    private static final Direction[] CHOICES = values();
    private static final long HORIZONTAL = pair(NORTH.flags, NORTHEAST.flags);
    private static final long OTHER = pair(WEST_NORTHWEST.flags, UP.flags);

    Direction(int flags) { this.flags = flags; }

    private static long pair(int high, int low) {
        return ((long) high << 32) | Integer.toUnsignedLong(low);
    }

    public boolean isCardinal() { return (flags & Flag.CARDINAL) > 0; }
    public boolean isOrdinal() { return (flags & Flag.ORDINAL) > 0; }
    public boolean isSecondaryOrdinal() { return (flags & Flag.SECONDARY_ORDINAL) > 0; }
    public boolean isUpright() { return (flags & Flag.UPRIGHT) > 0; }

    private static final class Table {
        static final Vector3[] UNIT = new Vector3[CHOICES.length];
        static final BlockVector3[] CELL = new BlockVector3[CHOICES.length];
        static final int[] ROTATION = new int[CHOICES.length];
        static final Direction[] BY_ROTATION = new Direction[16];

        static {
            double[] xyz = new double[3 * CHOICES.length];
            int[] records = new int[4 * CHOICES.length];
            if (!DirectionValues.table(xyz, records)) {
                throw new IllegalStateException("Inconsistent direction tables");
            }
            for (var d : CHOICES) {
                int i = d.ordinal();
                int u = i * 3;
                int p = i * 4;
                UNIT[i] = Vector3.at(xyz[u], xyz[u + 1], xyz[u + 2]);
                CELL[i] = BlockVector3.at(records[p], records[p + 1], records[p + 2]);
                int index = records[p + 3];
                ROTATION[i] = index;
                if (index >= 0) BY_ROTATION[index] = d;
            }
        }
    }

    public Vector3 toVector() { return Table.UNIT[ordinal()]; }
    public BlockVector3 toBlockVector() { return Table.CELL[ordinal()]; }

    public static Direction findClosest(Vector3 vector, int flags) {
        int chosen = DirectionValues.closest(vector.x(), vector.y(), vector.z(), flags,
            Flag.UPRIGHT, HORIZONTAL, OTHER);
        return chosen < 0 ? null : CHOICES[chosen];
    }

    public static List<Direction> valuesOf(int flags) {
        var selected = new ArrayList<Direction>();
        for (var d : CHOICES) {
            if ((~flags & d.flags) == 0) selected.add(d);
        }
        return selected;
    }

    public static Optional<Direction> fromRotationIndex(int rotation) {
        if (rotation < 0 || rotation >= 16) return Optional.empty();
        return Optional.of(Table.BY_ROTATION[rotation]);
    }

    public OptionalInt toRotationIndex() {
        int rotation = Table.ROTATION[ordinal()];
        return rotation < 0 ? OptionalInt.empty() : OptionalInt.of(rotation);
    }

    public static final class Flag {
        public static int CARDINAL = 1;
        public static int ORDINAL = 2;
        public static int SECONDARY_ORDINAL = 4;
        public static int UPRIGHT = 8;
        public static int ALL = CARDINAL | ORDINAL | SECONDARY_ORDINAL | UPRIGHT;
        private Flag() {}
    }
}
