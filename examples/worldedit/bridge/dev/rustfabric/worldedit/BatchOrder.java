// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import it.unimi.dsi.fastutil.ints.Int2IntOpenHashMap;
import it.unimi.dsi.fastutil.longs.Long2ObjectOpenHashMap;

/** Ask the running game's fastutil tables for the iteration order of a BlockMap of BaseBlocks. */
public final class BatchOrder {
    private BatchOrder() {}

    // Keep row indices instead of holding game objects. BlockMap visits state IDs first,
    // followed by the smaller table of blocks carrying NBT. A later write can move a
    // coordinate between the two tables.
    private static final class Cells {
        private final int first;
        private Int2IntOpenHashMap ids;
        private Int2IntOpenHashMap tagged;

        Cells(int first) {
            this.first = first;
        }

        void put(int[] keys, int row) {
            // Avoid a full 128-slot table for every isolated cell in a sparse edit.
            if (ids == null) {
                ids = new Int2IntOpenHashMap(64, 0.9f);
                insert(keys[first * 3 + 2], first);
            }
            insert(keys[row * 3 + 2], row);
        }

        private void insert(int cell, int row) {
            if (cell < 0) {
                if (tagged == null) tagged = new Int2IntOpenHashMap(1, 0.75f);
                tagged.put(~cell, row);
                ids.remove(~cell);
            } else {
                ids.put(cell, row);
                if (tagged != null) tagged.remove(cell);
            }
        }

        int write(int[] output, int offset) {
            if (ids == null) {
                output[offset] = first;
                return offset + 1;
            }
            for (var it = ids.values().iterator(); it.hasNext();) output[offset++] = it.nextInt();
            if (tagged != null) {
                for (var it = tagged.values().iterator(); it.hasNext();) output[offset++] = it.nextInt();
            }
            return offset;
        }
    }

    /** Three words per row: low group, high group, and cell (ones' complement for NBT). */
    public static int positions(int[] keys) {
        if (keys.length % 3 != 0) throw new IllegalArgumentException("Incomplete batch key");
        var groups = new Long2ObjectOpenHashMap<Cells>(4, 0.75f);
        for (int row = 0; row < keys.length / 3; row++) {
            int offset = row * 3;
            int cell = keys[offset + 2];
            if ((cell < 0 ? ~cell : cell) > 0xfffff) {
                throw new IllegalArgumentException("Invalid batch cell");
            }
            long group = Integer.toUnsignedLong(keys[offset]) | ((long) keys[offset + 1] << 32);
            Cells cells = groups.get(group);
            if (cells == null) groups.put(group, new Cells(row));
            else cells.put(keys, row);
        }
        int count = 0;
        for (Cells cells : groups.values()) count = cells.write(keys, count);
        return count;
    }
}
