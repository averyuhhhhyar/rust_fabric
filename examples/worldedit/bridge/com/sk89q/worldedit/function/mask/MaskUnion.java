// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;
import java.util.Collection;

public class MaskUnion extends MaskIntersection {
    public MaskUnion(Collection<Mask> masks) { super(masks); }
    public MaskUnion(Mask... masks) { super(masks); }

    @Override public boolean test(BlockVector3 point) {
        for (var mask : getMasks()) {
            if (mask.test(point)) return true;
        }
        return false;
    }

    @Override public Mask2D toMask2D() {
        return columns(getMasks(), MaskUnion2D::new);
    }
}
