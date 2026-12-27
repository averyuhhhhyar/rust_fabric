// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector2;
import java.util.Collection;

public class MaskUnion2D extends MaskIntersection2D {
    public MaskUnion2D(Collection<Mask2D> masks) { super(masks); }
    public MaskUnion2D(Mask2D... masks) { super(masks); }

    @Override public boolean test(BlockVector2 point) {
        for (var mask : getMasks()) {
            if (mask.test(point)) return true;
        }
        return false;
    }
}
