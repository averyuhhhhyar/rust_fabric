// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.block;

import com.sk89q.worldedit.world.block.BlockState;
import java.util.BitSet;
import java.util.HashMap;
import java.util.Map;

/** Per-platform numeric ids. Registration and reset run on the lifecycle thread. */
public final class BlockStateIdAccess {
    private static final Map<Integer, BlockState> STATES = new HashMap<>();
    private static final BitSet USED = new BitSet();
    private static BlockStateInternalId access;

    private BlockStateIdAccess() {}

    public interface BlockStateInternalId {
        int getInternalId(BlockState state);
        void setInternalId(BlockState state, int id);
    }

    public static void setBlockStateInternalId(BlockStateInternalId value) { access = value; }

    public static int invalidId() { return -1; }

    public static boolean isValidInternalId(int id) { return id != invalidId(); }

    public static int getBlockStateId(BlockState state) { return access.getInternalId(state); }

    public static BlockState getBlockStateById(int id) { return STATES.get(id); }

    public static void register(BlockState state, int id) {
        int slot = isValidInternalId(id) ? id : USED.nextClearBit(0);
        BlockState previous = STATES.get(slot);
        if (previous != null && previous != state) {
            throw new IllegalStateException("BlockState " + state + " is using the same block ID ("
                + slot + ") as BlockState " + previous);
        }
        access.setInternalId(state, slot);
        STATES.put(slot, state);
        USED.set(slot);
    }

    public static void clear() {
        for (BlockState state : STATES.values()) access.setInternalId(state, invalidId());
        USED.clear();
        STATES.clear();
    }
}
