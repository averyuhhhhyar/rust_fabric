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
            int x = rows[offset], y = rows[offset + 1], z = rows[offset + 2];
            long group = ((x >>> 6) & 0xfffffL)
                | (((z >>> 6) & 0xfffffL) << 20) | ((long) (y >>> 8) << 40);
            int cell = (x & 63) | ((z & 63) << 6) | ((y & 255) << 12);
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

    public static int witness(int[] rows) {
        if (rows.length % 4 != 0 || rows.length > 4 * 65536) {
            throw new IllegalArgumentException("Invalid trace rows");
        }
        var accepted = new Points();
        var attempted = new Points();
        for (int i = 0; i < rows.length; i += 4) {
            if (rows[i + 3] == 0) {
                accepted.add(rows, i);
            }
            attempted.add(rows, i);
        }
        // The first active extent is below the mask. The outer extent
        // then contributes all the touches that did not pass the mask.
        var union = new Points();
        accepted.appendTo(union, rows);
        attempted.appendTo(union, rows);
        for (var cells : union.groups.values()) {
            for (var it = cells.values().iterator(); it.hasNext();) {
                int offset = it.nextInt();
                if (rows[offset + 3] != 0) {
                    return offset / 4;
                }
            }
        }
        return -1;
    }
}
