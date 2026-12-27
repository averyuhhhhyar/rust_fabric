// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.mask.Mask2D;
import com.sk89q.worldedit.math.BlockVector2;
import java.util.Objects;

public class FlatRegionMaskingFilter implements FlatRegionFunction {
    private final Mask2D mask;
    private final FlatRegionFunction function;

    public FlatRegionMaskingFilter(Mask2D mask, FlatRegionFunction function) {
        this.function = Objects.requireNonNull(function);
        this.mask = Objects.requireNonNull(mask);
    }

    @Override public boolean apply(BlockVector2 position) throws WorldEditException {
        return mask.test(position) && function.apply(position);
    }
}
