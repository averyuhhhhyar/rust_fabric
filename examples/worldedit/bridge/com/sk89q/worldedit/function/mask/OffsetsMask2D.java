// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.google.common.collect.ImmutableSet;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Direction;
import java.util.List;
import java.util.Objects;
import static com.google.common.base.Preconditions.checkArgument;

public class OffsetsMask2D extends AbstractMask2D {
    private static final ImmutableSet<BlockVector2> NEIGHBORS =
        Direction.valuesOf(Direction.Flag.CARDINAL).stream().map(Direction::toBlockVector).map(BlockVector3::toBlockVector2)
            .collect(ImmutableSet.toImmutableSet());

    private final Mask2D child;
    private final boolean skipSelf;
    private final int minimum;
    private final int maximum;
    private final ImmutableSet<BlockVector2> points;

    public static Builder builder(Mask2D mask) { return new Builder().mask(mask); }

    public static OffsetsMask2D single(Mask2D mask, BlockVector2 offset) {
        return builder(mask).offsets(List.of(offset)).maxMatches(1).build();
    }

    public static final class Builder {
        private Mask2D child;
        private boolean skipSelf;
        private int minimum = 1;
        private int maximum = Integer.MAX_VALUE;
        private ImmutableSet<BlockVector2> points = NEIGHBORS;

        private Builder() {}
        public Builder mask(Mask2D value) { child = value; return this; }
        public Builder excludeSelf(boolean value) { skipSelf = value; return this; }
        public Builder minMatches(int value) { minimum = value; return this; }
        public Builder maxMatches(int value) { maximum = value; return this; }
        public Builder offsets(Iterable<BlockVector2> values) {
            points = ImmutableSet.copyOf(values);
            return this;
        }
        public OffsetsMask2D build() { return new OffsetsMask2D(this); }
    }

    private OffsetsMask2D(Builder settings) {
        child = Objects.requireNonNull(settings.child);
        skipSelf = settings.skipSelf;
        minimum = settings.minimum;
        maximum = settings.maximum;
        points = settings.points;
        checkArgument(minimum <= maximum, "minMatches must be less than or equal to maxMatches");
        checkArgument(minimum >= 0, "minMatches must be greater than or equal to 0");
        checkArgument(minimum <= points.size(), "minMatches must be less than or equal to the number of offsets");
        checkArgument(!points.isEmpty(), "offsets must have at least one element");
    }

    public Mask2D getMask() { return child; }
    public boolean getExcludeSelf() { return skipSelf; }
    public int getMinMatches() { return minimum; }
    public int getMaxMatches() { return maximum; }
    public ImmutableSet<BlockVector2> getOffsets() { return points; }

    @Override
    public boolean test(BlockVector2 point) {
        if (skipSelf && child.test(point)) return false;
        int count = 0;
        // A child can be stateful. Visit all offsets unless a maximum was exceeded.
        for (var delta : points) {
            if (child.test(point.add(delta)) && ++count > maximum) return false;
        }
        return count >= minimum;
    }
}
