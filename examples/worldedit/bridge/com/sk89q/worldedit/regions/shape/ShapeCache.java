// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.shape;

import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import dev.rustfabric.worldedit.ShellCallbacks;
import java.util.Iterator;
import java.util.function.BiFunction;
import java.util.function.Supplier;

/** Native probes determine the shell. Only the invoking JVM holds the actual
 * material, callback identity and cached misses across repeated generations. */
final class ShapeCache<T> {
    interface Writer<T> {
        boolean set(BlockVector3 point, T material) throws MaxChangedBlocksException;
    }

    private static final Object OUTSIDE = new Object();
    private final BlockVector3 minimum;
    private final BlockVector3 maximum;
    private Object[] cache;

    ShapeCache(Region extent) {
        minimum = extent.getMinimumPoint();
        maximum = extent.getMaximumPoint();
    }

    @SuppressWarnings("unchecked")
    private T inside(int slot) {
        // The native walk stops at the first cached miss, so this slot
        // was populated by a successful callback on this shape.
        return (T) cache[slot];
    }

    int generate(Supplier<Iterable<BlockVector3>> extent, boolean hollow, T fallback,
            BiFunction<BlockVector3, T, T> read, Writer<T> write) throws MaxChangedBlocksException {
        class Call extends ShellCallbacks {
            private Iterator<BlockVector3> iterator;
            private BlockVector3 position;
            private int center;

            int run() throws MaxChangedBlocksException { return visit(minimum, maximum, hollow); }

            @Override protected int next(int[] frame, int slot) throws MaxChangedBlocksException {
                if (iterator == null) {
                    if (hollow && cache == null) cache = new Object[frame[0]];
                    iterator = extent.get().iterator();
                }
                boolean changed = false;
                if (slot != -1) {
                    T value = hollow ? inside(slot) : read.apply(position, fallback);
                    changed = value != null && write.set(position, value);
                }
                if (!iterator.hasNext()) return changed ? 1 : 0;
                position = iterator.next();
                if (hollow) {
                    frame[0] = position.x();
                    frame[1] = position.y();
                    frame[2] = position.z();
                    // Match Grid.index: XZY including a one-cell halo.
                    int depth = maximum.z() - minimum.z() + 3;
                    int height = maximum.y() - minimum.y() + 3;
                    int column = (position.x() - minimum.x() + 1) * depth + position.z() - minimum.z() + 1;
                    center = column * height + position.y() - minimum.y() + 1;
                }
                return changed ? 3 : 2;
            }

            @Override protected int sample(int[] frame, int count) {
                for (int i = 0; i < count; i++) {
                    int index = i * 4;
                    int slot = frame[index];
                    if (cache[slot] == null) {
                        var point = BlockVector3.at(frame[index + 1], frame[index + 2], frame[index + 3]);
                        // A biome probe at a neighbor inherits the resolved
                        // center biome, even when the center was cached.
                        T value = read.apply(point, slot == center ? fallback : inside(center));
                        cache[slot] = value == null ? OUTSIDE : value;
                    }
                    if (cache[slot] == OUTSIDE) return i;
                }
                return count;
            }
        }
        return new Call().run();
    }
}
