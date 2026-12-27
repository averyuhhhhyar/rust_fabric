// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import java.util.Iterator;

/** Synchronous access to a plugin's live extent, region iterator and pattern. */
public final class HollowRegion {
    private final EditSession edit;
    private final Region region;
    private Iterator<BlockVector3> points;
    private Throwable failure;

    private HollowRegion(EditSession edit, Region region) {
        this.edit = edit;
        this.region = region;
    }

    // Negative batches contain face seeds. After an opening, the planner
    // must exhaust that seed's entire flood before trying the next seed.
    public static int read(Object owner, int[] frame, int count) {
        var call = (HollowRegion) owner;
        try {
            if (count == 0) return call.layer(frame);
            int length = Math.abs(count);
            for (int i = 0; i < length; i++) {
                int row = i * 4;
                var point = BlockVector3.at(frame[row + 1], frame[row + 2], frame[row + 3]);
                if (call.edit.getBlock(point).getBlockType().getMaterial().isSolid()) {
                    frame[row] = 0;
                } else if (frame[row] != 0 || !call.region.contains(point)) {
                    frame[row] = 1;
                } else {
                    frame[row] = 2;
                    if (count < 0) return i + 1;
                }
            }
            return length;
        } catch (RuntimeException | Error failure) {
            call.failure = failure;
            return -1;
        }
    }

    private int layer(int[] frame) {
        if (points == null) points = region.iterator();
        int n = 0;
        while (n < frame.length / 4) {
            if (!points.hasNext()) {
                points = null;
                break;
            }
            var point = points.next();
            frame[n * 3] = point.x();
            frame[n * 3 + 1] = point.y();
            frame[n * 3 + 2] = point.z();
            n++;
        }
        return n;
    }

    public static int apply(EditSession edit, Region region, int thickness, Pattern pattern)
            throws MaxChangedBlocksException {
        var call = new HollowRegion(edit, region);
        var min = region.getMinimumPoint();
        var max = region.getMaximumPoint();
        int[] frame = new int[256 * 4];
        frame[0] = min.x();
        frame[1] = min.y();
        frame[2] = min.z();
        frame[3] = max.x();
        frame[4] = max.y();
        frame[5] = max.z();
        byte[] mask = (byte[]) ShellProbe.hollow(call, frame, thickness);
        if (call.failure instanceof RuntimeException error) throw error;
        if (call.failure instanceof Error error) throw error;
        if (mask == null) throw new IllegalArgumentException("Invalid or oversized hollow operation");
        int height = max.y() - min.y() + 1;
        int depth = max.z() - min.z() + 1;
        int changed = 0;
        // Resolve callbacks and the next iteration only after the preceding
        // write, including mask or limit failure. The packed mask is XZY.
        for (var point : region) {
            if (point.x() < min.x() || point.y() < min.y() || point.z() < min.z()
                    || point.x() > max.x() || point.y() > max.y() || point.z() > max.z()) {
                throw new IllegalArgumentException("Region changed during hollowing");
            }
            int xz = (point.x() - min.x()) * depth + (point.z() - min.z());
            if (mask[xz * height + (point.y() - min.y())] != 0
                    && edit.setBlock(point, pattern.applyBlock(point))) changed++;
        }
        return changed;
    }
}
