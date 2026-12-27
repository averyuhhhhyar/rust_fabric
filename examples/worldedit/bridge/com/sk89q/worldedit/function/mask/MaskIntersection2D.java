// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector2;
import java.util.Arrays;
import java.util.Collection;
import java.util.HashSet;
import java.util.Set;

public class MaskIntersection2D extends AbstractMask2D {
    private final Set<Mask2D> masks = new HashSet<>();

    public MaskIntersection2D(Collection<Mask2D> values) { masks.addAll(values); }
    public MaskIntersection2D(Mask2D... values) { this(Arrays.asList(values)); }
    public void add(Collection<Mask2D> values) { masks.addAll(values); }
    public void add(Mask2D... values) { add(Arrays.asList(values)); }
    public Collection<Mask2D> getMasks() { return masks; }

    @Override
    public boolean test(BlockVector2 vector) {
        if (masks.isEmpty()) return false;
        for (var mask : masks) {
            if (!mask.test(vector)) return false;
        }
        return true;
    }
}
