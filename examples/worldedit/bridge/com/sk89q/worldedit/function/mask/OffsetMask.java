// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;
import java.util.Objects;

/** @deprecated Prefer {@link OffsetsMask#single} for new masks. */
@Deprecated
public class OffsetMask extends AbstractMask {
    private Mask mask;
    private BlockVector3 offset;

    public OffsetMask(Mask mask, BlockVector3 offset) {
        this.mask = Objects.requireNonNull(mask);
        this.offset = Objects.requireNonNull(offset);
    }

    public Mask getMask() { return mask; }
    public void setMask(Mask mask) { this.mask = Objects.requireNonNull(mask); }
    public BlockVector3 getOffset() { return offset; }
    public void setOffset(BlockVector3 offset) { this.offset = Objects.requireNonNull(offset); }

    @Override public boolean test(BlockVector3 point) {
        return getMask().test(point.add(offset));
    }

    @Override public Mask2D toMask2D() {
        var column = getMask().toMask2D();
        return column == null ? null : OffsetsMask2D.single(column, getOffset().toBlockVector2());
    }
}
