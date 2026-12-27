// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;

/** Compare immutable states at corresponding points, ignoring block entities. */
public final class MatchMask extends AbstractMask {
    private final Extent source;
    private final Extent target;
    private final BlockVector3 offset;

    public MatchMask(Extent source, Extent target) {
        this(source, target, BlockVector3.ZERO);
    }

    public MatchMask(Extent source, Extent target, BlockVector3 offset) {
        this.source = source;
        this.target = target;
        this.offset = offset;
    }

    @Override
    public boolean test(BlockVector3 point) {
        return source.getBlock(point).equals(target.getBlock(point.add(offset)));
    }
}
