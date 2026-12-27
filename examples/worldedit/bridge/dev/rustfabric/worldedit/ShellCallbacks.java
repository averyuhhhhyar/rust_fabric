// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector3;

/** One invocation on the originating thread. Never send plugin objects or exceptions through a bulk array. */
public abstract class ShellCallbacks {
    private Throwable failure;

    protected abstract int next(int[] frame, int slot) throws MaxChangedBlocksException;
    protected abstract int sample(int[] frame, int count);

    protected final int visit(BlockVector3 min, BlockVector3 max, boolean hollow)
            throws MaxChangedBlocksException {
        int[] frame = new int[28]; // Seven probes, each a material index followed by XYZ.
        frame[0] = min.x();
        frame[1] = min.y();
        frame[2] = min.z();
        frame[3] = max.x();
        frame[4] = max.y();
        frame[5] = max.z();
        int changed = ShellProbe.visit(this, frame, hollow);
        if (failure instanceof MaxChangedBlocksException limit) throw limit;
        if (failure instanceof RuntimeException exception) throw exception;
        if (failure instanceof Error error) throw error;
        if (changed < 0) throw new IllegalArgumentException("Invalid or oversized shell region");
        return changed;
    }

    public static int advance(Object owner, int[] frame, int slot) {
        var call = (ShellCallbacks) owner;
        try {
            return call.next(frame, slot);
        } catch (MaxChangedBlocksException | RuntimeException | Error failure) {
            call.failure = failure;
            return -1;
        }
    }

    public static int probe(Object owner, int[] frame, int count) {
        var call = (ShellCallbacks) owner;
        try {
            return call.sample(frame, count);
        } catch (RuntimeException | Error failure) {
            call.failure = failure;
            return -1;
        }
    }
}
