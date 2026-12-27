// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.google.common.collect.ImmutableSet;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Direction;
import java.util.List;
import java.util.Objects;
import static com.google.common.base.Preconditions.checkArgument;

public class OffsetsMask extends AbstractMask {
    private static final ImmutableSet<BlockVector3> NEIGHBORS =
        Direction.valuesOf(Direction.Flag.CARDINAL | Direction.Flag.UPRIGHT).stream().map(Direction::toBlockVector)
            .collect(ImmutableSet.toImmutableSet());

    private final Mask child;
    private final boolean skipSelf;
    private final int minimum;
    private final int maximum;
    private final ImmutableSet<BlockVector3> points;

    public static Builder builder(Mask mask) { return new Builder().mask(mask); }

    public static OffsetsMask adjacent(Mask mask) { return builder(mask).build(); }

    public static OffsetsMask single(Mask mask, BlockVector3 offset) {
        return builder(mask).offsets(List.of(offset)).maxMatches(1).build();
    }

    public static final class Builder {
        private Mask child;
        private boolean skipSelf;
        private int minimum = 1;
        private int maximum = Integer.MAX_VALUE;
        private ImmutableSet<BlockVector3> points = NEIGHBORS;

        private Builder() {}
        public Builder mask(Mask value) { child = value; return this; }
        public Builder excludeSelf(boolean value) { skipSelf = value; return this; }
        public Builder minMatches(int value) { minimum = value; return this; }
        public Builder maxMatches(int value) { maximum = value; return this; }
        public Builder offsets(Iterable<BlockVector3> values) {
            points = ImmutableSet.copyOf(values);
            return this;
        }
        public OffsetsMask build() { return new OffsetsMask(this); }
    }

    private OffsetsMask(Builder settings) {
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

    public Mask getMask() { return child; }
    public boolean getExcludeSelf() { return skipSelf; }
    public int getMinMatches() { return minimum; }
    public int getMaxMatches() { return maximum; }
    public ImmutableSet<BlockVector3> getOffsets() { return points; }

    @Override
    public boolean test(BlockVector3 point) {
        if (skipSelf && child.test(point)) return false;
        int count = 0;
        // A child can be stateful. Visit all offsets unless a maximum was exceeded.
        for (var delta : points) {
            if (child.test(point.add(delta)) && ++count > maximum) return false;
        }
        return count >= minimum;
    }

    @Override
    public Mask2D toMask2D() {
        Mask2D column = child.toMask2D();
        if (column == null) return null;
        return OffsetsMask2D.builder(column).minMatches(minimum).maxMatches(maximum)
            .excludeSelf(skipSelf).offsets(points.stream().map(BlockVector3::toBlockVector2).toList()).build();
    }
}
