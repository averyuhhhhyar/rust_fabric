// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashSet;
import java.util.Set;

public class MaskIntersection extends AbstractMask {
    private final Set<Mask> masks = new HashSet<>();

    public MaskIntersection(Collection<Mask> values) { masks.addAll(values); }
    public MaskIntersection(Mask... values) { this(Arrays.asList(values)); }
    public void add(Collection<Mask> values) { masks.addAll(values); }
    public void add(Mask... values) { add(Arrays.asList(values)); }
    public Collection<Mask> getMasks() { return masks; }

    @Override
    public boolean test(BlockVector3 vector) {
        if (masks.isEmpty()) return false;
        for (var mask : masks) {
            if (!mask.test(vector)) return false;
        }
        return true;
    }

    @Override
    public Mask2D toMask2D() {
        return columns(masks, MaskIntersection2D::new);
    }

    static Mask2D columns(Collection<Mask> source,
                          java.util.function.Function<Collection<Mask2D>, Mask2D> combine) {
        var columns = new java.util.ArrayList<Mask2D>(source.size());
        for (var mask : source) {
            var column = mask.toMask2D();
            if (column == null) return null;
            columns.add(column);
        }
        return combine.apply(columns);
    }
}
