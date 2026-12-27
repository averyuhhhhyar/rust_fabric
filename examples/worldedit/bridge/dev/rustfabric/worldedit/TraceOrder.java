// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import it.unimi.dsi.fastutil.ints.Int2IntOpenHashMap;
import it.unimi.dsi.fastutil.longs.Long2ObjectOpenHashMap;

/**
 * Select a representative rejected write for EditSession.dumpTracingInformation.
 * WorldEdit's BlockMap visits the groups and cells in the order of the running
 * game's fastutil tables. The insertion order alone gives the wrong location.
 */
public final class TraceOrder {
    private TraceOrder() {}

    private static final class Points {
        private final Long2ObjectOpenHashMap<Int2IntOpenHashMap> groups =
            new Long2ObjectOpenHashMap<>(4, 0.75f);

        void add(int[] rows, int offset) {
            long group = Integer.toUnsignedLong(rows[offset]) | ((long) rows[offset + 1] << 32);
            int cell = rows[offset + 2];
            var cells = groups.get(group);
            if (cells == null) {
                cells = new Int2IntOpenHashMap(64, 0.9f);
                groups.put(group, cells);
            }
            cells.put(cell, offset);
        }

        void appendTo(Points union, int[] rows) {
            for (var cells : groups.values()) {
                for (var it = cells.values().iterator(); it.hasNext();) {
                    union.add(rows, it.nextInt());
                }
            }
        }
    }

    /** Return indices in BlockMap order, keeping the last prior state for each cell. */
    public static int positions(int[] keys) {
        if (keys.length % 3 != 0) throw new IllegalArgumentException("Invalid post-edit keys");
        var positions = new Points();
        for (int offset = 0; offset < keys.length; offset += 3) {
            positions.add(keys, offset);
        }
        int count = 0;
        for (var cells : positions.groups.values()) {
            for (var it = cells.values().iterator(); it.hasNext();) {
                keys[count++] = it.nextInt() / 3;
            }
        }
        return count;
    }

    /** Four words per attempt: low group, high group, inner key and action bits (-1 for a world no-op). */
    public static long witness(int[] rows) {
        if (rows.length % 4 != 0 || rows.length > 4 * 262144) {
            throw new IllegalArgumentException("Invalid trace rows");
        }
        var accepted = new Points();
        var attempted = new Points();
        for (int i = 0; i < rows.length; i += 4) {
            if (rows[i + 3] <= 0) {
                accepted.add(rows, i);
            }
            attempted.add(rows, i);
            // Each sparse group allocates an inner table in up to three
            // maps. Use Rust's first rejection if the budget is exhausted.
            if (attempted.groups.size() > 4096) {
                return -1;
            }
        }
        // The first active extent is below the mask. The outer extent
        // then contributes all the touches that did not pass the mask.
        var union = new Points();
        accepted.appendTo(union, rows);
        attempted.appendTo(union, rows);
        int masked = -1;
        int unchanged = -1;
        for (var cells : union.groups.values()) {
            for (var it = cells.values().iterator(); it.hasNext();) {
                int offset = it.nextInt();
                if (rows[offset + 3] > 0 && masked < 0) {
                    masked = offset / 4;
                } else if (rows[offset + 3] < 0 && unchanged < 0) {
                    unchanged = offset / 4;
                }
            }
        }
        return Integer.toUnsignedLong(masked) | ((long) unchanged << 32);
    }
}
