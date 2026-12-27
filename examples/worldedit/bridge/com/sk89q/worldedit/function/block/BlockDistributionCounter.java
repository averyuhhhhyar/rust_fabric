// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.block;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Countable;
import com.sk89q.worldedit.world.block.BlockState;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;

/** The public visitor exposes live, replaceable JVM rows. The server command
 * uses the batched Rust counter and does not instantiate this adapter. */
public class BlockDistributionCounter implements RegionFunction {
    private final Extent extent;
    private final Mask mask;
    private final boolean separateStates;
    private final List<Countable<BlockState>> rows = new ArrayList<>();
    private final HashMap<BlockState, Countable<BlockState>> byState = new HashMap<>();

    public BlockDistributionCounter(Extent extent, boolean separateStates) {
        this(extent, null, separateStates);
    }

    public BlockDistributionCounter(Extent extent, Mask mask, boolean separateStates) {
        this.extent = extent;
        this.mask = mask == null ? Masks.alwaysTrue() : mask;
        this.separateStates = separateStates;
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        if (!mask.test(point)) return false;
        var state = extent.getBlock(point);
        if (!separateStates) state = state.getBlockType().getDefaultState();
        var row = byState.get(state);
        if (row == null) {
            row = new Countable<>(state, 1);
            byState.put(state, row);
            rows.add(row);
        } else {
            row.increment();
        }
        return true;
    }

    public List<Countable<BlockState>> getDistribution() {
        // Honor caller-defined compareTo. Reversing the stable result also
        // reverses ties on *every* invocation, even with no new visits.
        Collections.sort(rows);
        Collections.reverse(rows);
        return rows;
    }
}
