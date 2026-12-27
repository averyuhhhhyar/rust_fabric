// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector2;
import java.util.Objects;

/** @deprecated Prefer {@link OffsetsMask2D#single} for new masks. */
@Deprecated
public class OffsetMask2D extends AbstractMask2D {
    private Mask2D mask;
    private BlockVector2 offset;

    public OffsetMask2D(Mask2D mask, BlockVector2 offset) {
        this.mask = Objects.requireNonNull(mask);
        this.offset = Objects.requireNonNull(offset);
    }

    public Mask2D getMask() { return mask; }
    public void setMask(Mask2D mask) { this.mask = Objects.requireNonNull(mask); }
    public BlockVector2 getOffset() { return offset; }
    public void setOffset(BlockVector2 offset) { this.offset = Objects.requireNonNull(offset); }

    @Override public boolean test(BlockVector2 point) {
        return getMask().test(point.add(offset));
    }
}
