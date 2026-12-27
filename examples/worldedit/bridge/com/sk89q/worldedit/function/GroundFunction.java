// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.Objects;

public class GroundFunction implements LayerFunction {
    private final RegionFunction action;
    private Mask mask;
    private int affected;

    public GroundFunction(Mask mask, RegionFunction action) {
        this.mask = Objects.requireNonNull(mask);
        this.action = Objects.requireNonNull(action);
    }

    public Mask getMask() { return mask; }
    public void setMask(Mask mask) { this.mask = Objects.requireNonNull(mask); }
    public int getAffected() { return affected; }
    @Override public boolean isGround(BlockVector3 point) { return mask.test(point); }

    @Override
    public boolean apply(BlockVector3 point, int depth) throws WorldEditException {
        if (depth != 0 || !action.apply(point)) return false;
        affected++;
        return true;
    }
}
