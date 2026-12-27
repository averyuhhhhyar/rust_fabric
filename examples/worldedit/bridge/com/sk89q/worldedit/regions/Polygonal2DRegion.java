// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.RegionGeometry;
import dev.rustfabric.worldedit.RegionResize;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Iterator;
import java.util.List;
import java.util.NoSuchElementException;
import java.util.StringJoiner;

public class Polygonal2DRegion extends AbstractRegion implements FlatRegion {
    private List<BlockVector2> points;
    private BlockVector2 min;
    private BlockVector2 max;
    private int minY;
    private int maxY;
    private boolean hasY;

    public Polygonal2DRegion() {
        this((World) null);
    }

    public Polygonal2DRegion(World world) {
        this(world, List.of(), 0, 0);
        hasY = false;
    }

    @SuppressWarnings("this-escape")
    public Polygonal2DRegion(World world, List<BlockVector2> points, int minY, int maxY) {
        super(world);
        this.points = new ArrayList<>(points);
        this.minY = minY;
        this.maxY = maxY;
        hasY = true;
        recalculate();
    }

    public Polygonal2DRegion(Polygonal2DRegion source) {
        this(source.world, source.points, source.minY, source.maxY);
        hasY = source.hasY;
    }

    public List<BlockVector2> getPoints() { return Collections.unmodifiableList(points); }
    public int size() { return points.size(); }
    @Override public int getWidth() { return max.x() - min.x() + 1; }
    @Override public int getLength() { return max.z() - min.z() + 1; }
    @Override public int getHeight() { return maxY - minY + 1; }

    public int getMinimumY() { return minY; }
    public int getMaximumY() { return maxY; }
    public BlockVector3 getMinimumPoint() { return min.toBlockVector3(minY); }
    public BlockVector3 getMaximumPoint() { return max.toBlockVector3(maxY); }

    protected void recalculate() {
        if (points.isEmpty()) {
            min = max = BlockVector2.ZERO;
            minY = maxY = 0;
            return;
        }
        min = max = points.getFirst();
        for (var point : points) {
            min = min.getMinimum(point);
            max = max.getMaximum(point);
        }
        int low = Math.min(minY, maxY);
        int high = Math.max(minY, maxY);
        minY = Math.min(Math.max(getWorldMinY(), low), getWorldMaxY());
        maxY = Math.min(Math.max(getWorldMinY(), high), getWorldMaxY());
    }

    public void setMinimumY(int y) {
        hasY = true;
        minY = y;
        recalculate();
    }

    public void setMaximumY(int y) {
        hasY = true;
        maxY = y;
        recalculate();
    }

    public void addPoint(BlockVector2 point) {
        points.add(point);
        recalculate();
    }

    public void addPoint(int index, BlockVector2 point) {
        points.add(index, point);
        recalculate();
    }

    public void addPoint(BlockVector3 point) {
        points.add(point.toBlockVector2());
        recalculate();
    }

    public boolean expandY(int y) {
        if (!hasY) {
            hasY = true;
            minY = maxY = y;
        } else if (y < minY) {
            minY = y;
        } else if (y > maxY) {
            maxY = y;
        } else {
            return false;
        }
        return true;
    }

    @Override public void expand(BlockVector3... changes) throws RegionOperationException {
        resize(changes, false);
    }

    @Override public void contract(BlockVector3... changes) throws RegionOperationException {
        resize(changes, true);
    }

    private void resize(BlockVector3[] changes, boolean contract) throws RegionOperationException {
        int[] heights = {minY, maxY};
        for (var delta : changes) {
            int status = RegionResize.adjust(heights, delta.x(), delta.y(), delta.z(), contract);
            if (status < 0) throw new IllegalStateException("Invalid polygon bounds");
            if (status == 0) {
                String key = contract ? "worldedit.selection.polygon2d.error.contract-only-vertical"
                    : "worldedit.selection.polygon2d.error.expand-only-vertical";
                throw new RegionOperationException(TranslatableComponent.of(key));
            }
            // A later invalid vector must not roll back earlier vertical changes.
            minY = heights[0];
            maxY = heights[1];
        }
        recalculate();
    }

    @Override public void shift(BlockVector3 change) {
        points.replaceAll(point -> point.add(change.x(), change.z()));
        minY += change.y();
        maxY += change.y();
        recalculate();
    }

    // polygonize() exposes the backing list in WorldEdit. Capture current
    // values at each operation instead of caching a potentially stale array.
    private static int[] vertices(List<BlockVector2> points) {
        int[] coordinates = new int[Math.multiplyExact(points.size(), 2)];
        int index = 0;
        for (var point : points) {
            coordinates[index++] = point.x();
            coordinates[index++] = point.z();
        }
        return coordinates;
    }

    @Override
    public long getVolume() {
        if (size() < 3) return 0;
        long count = RegionGeometry.volume(vertices(points), minY, maxY);
        if (count < 0) throw new ArithmeticException("Unrepresentable polygon volume");
        return count;
    }

    public boolean contains(BlockVector3 position) {
        return contains(points, minY, maxY, position);
    }

    public static boolean contains(List<BlockVector2> points, int minY, int maxY, BlockVector3 position) {
        if (points.size() < 3 || position.y() < minY || position.y() > maxY) return false;
        int result = RegionGeometry.contains(vertices(points), position.x(), position.z());
        if (result < 0) throw new IllegalArgumentException("Invalid polygon vertices");
        return result != 0;
    }

    public Iterable<BlockVector2> asFlatRegion() {
        return () -> RegionPages.columns(this, vertices(points));
    }

    public Iterator<BlockVector3> iterator() {
        // Unlike cuboids, WorldEdit walks every Y in a polygon column first.
        final var columns = asFlatRegion().iterator();
        int low = minY;
        int high = maxY;
        return new Iterator<>() {
            private BlockVector2 column;
            private int y = low;
            public boolean hasNext() { return column != null || columns.hasNext(); }
            public BlockVector3 next() {
                if (!hasNext()) throw new NoSuchElementException();
                if (column == null) column = columns.next();
                var block = column.toBlockVector3(y);
                if (y < high) {
                    y++;
                } else {
                    y = low;
                    column = null;
                }
                return block;
            }
        };
    }

    @Override
    public List<BlockVector2> polygonize(int maxPoints) {
        if (maxPoints >= 0 && maxPoints < size()) {
            throw new IllegalArgumentException("Cannot polygonize a this Polygonal2DRegion into the amount of points given.");
        }
        return points;
    }

    @Override
    public Polygonal2DRegion clone() {
        var copy = (Polygonal2DRegion) super.clone();
        copy.points = new ArrayList<>(points);
        return copy;
    }

    @Override
    public String toString() {
        var result = new StringJoiner(" - ");
        for (var point : points) result.add("(" + point.x() + ", " + point.z() + ")");
        return result + " * (" + minY + " - " + maxY + ")";
    }
}
