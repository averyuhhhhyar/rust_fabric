// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.visitor;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.LayerFunction;
import com.sk89q.worldedit.function.mask.Mask2D;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.operation.RunContext;
import com.sk89q.worldedit.regions.FlatRegion;
import java.util.Objects;

/** The callbacks can replace the active mask and mutate subsequent columns. */
public class LayerVisitor implements Operation {
    private final FlatRegion region;
    private final LayerFunction function;
    private final int lower;
    private final int upper;
    private Mask2D mask = Masks.alwaysTrue2D();

    public LayerVisitor(FlatRegion region, int minY, int maxY, LayerFunction function) {
        this.region = Objects.requireNonNull(region);
        if (minY > maxY) throw new IllegalArgumentException("minY <= maxY required");
        this.function = Objects.requireNonNull(function);
        lower = minY;
        upper = maxY;
    }

    public Mask2D getMask() { return mask; }
    public void setMask(Mask2D mask) { this.mask = Objects.requireNonNull(mask); }

    @Override
    public Operation resume(RunContext run) throws WorldEditException {
        for (var column : region.asFlatRegion()) {
            if (!mask.test(column) || function.isGround(column.toBlockVector3(upper + 1))) continue;
            // A long cursor keeps the last decrement from wrapping at Integer.MIN_VALUE.
            int depth = 0;
            for (long y = upper; y >= lower; y--) {
                var point = column.toBlockVector3((int) y);
                if (depth == 0 && !function.isGround(point)) continue;
                if (!function.apply(point, depth++)) break;
            }
        }
        return null;
    }

    @Override public void cancel() {}
}
