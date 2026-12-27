// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.block;

import com.sk89q.worldedit.world.block.BlockState;
import java.util.BitSet;
import java.util.concurrent.ConcurrentHashMap;
import java.util.Map;

/** Per-platform numeric ids. Registration and reset run on the lifecycle thread. */
public final class BlockStateIdAccess {
    private static final Map<Integer, BlockState> STATES = new ConcurrentHashMap<>();
    private static final BitSet USED = new BitSet();
    private static BlockStateInternalId access;
    private static final ThreadLocal<Resolver> LIVE = new ThreadLocal<>();

    /** Only resolve missing states on the active platform's server thread. */
    public interface Resolver {
        int id(BlockState state);
        BlockState state(int id);

        static void bind(Resolver resolver) {
            if (LIVE.get() != null || !STATES.isEmpty()) throw new IllegalStateException("State ids already bound");
            LIVE.set(java.util.Objects.requireNonNull(resolver));
        }
    }

    private BlockStateIdAccess() {}

    public interface BlockStateInternalId {
        int getInternalId(BlockState state);
        void setInternalId(BlockState state, int id);
    }

    public static void setBlockStateInternalId(BlockStateInternalId value) { access = value; }

    public static int invalidId() { return -1; }

    public static boolean isValidInternalId(int id) { return id != invalidId(); }

    public static int getBlockStateId(BlockState state) {
        int known = access.getInternalId(state);
        if (isValidInternalId(known)) return known;
        Resolver resolver = LIVE.get();
        if (resolver == null) return known;
        int id = resolver.id(state);
        if (isValidInternalId(id)) register(state, id);
        return id;
    }

    public static BlockState getBlockStateById(int id) {
        BlockState known = STATES.get(id);
        if (known != null || id < 0) return known;
        Resolver resolver = LIVE.get();
        if (resolver == null) return null;
        BlockState state = resolver.state(id);
        if (state != null) register(state, id);
        return state;
    }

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
        LIVE.remove();
        for (BlockState state : STATES.values()) access.setInternalId(state, invalidId());
        USED.clear();
        STATES.clear();
    }
}
