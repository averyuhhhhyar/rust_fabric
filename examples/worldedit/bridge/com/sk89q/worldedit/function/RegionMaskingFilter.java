// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.Objects;

public class RegionMaskingFilter implements RegionFunction {
    private final Mask mask;
    private final RegionFunction action;

    public RegionMaskingFilter(Mask mask, RegionFunction function) {
        action = Objects.requireNonNull(function);
        this.mask = Objects.requireNonNull(mask);
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        return mask.test(point) && action.apply(point);
    }
}
