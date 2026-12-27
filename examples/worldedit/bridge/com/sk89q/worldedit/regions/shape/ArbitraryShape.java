// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.shape;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.ShellCallbacks;
import java.util.Iterator;

/** Retain the material identity provided by each pattern and subclass callback. */
public abstract class ArbitraryShape {
    protected final Region extent;
    private final BlockVector3 minimum;
    private final BlockVector3 maximum;
    private static final Object OUTSIDE = new Object();
    private Object[] cache;

    public ArbitraryShape(Region extent) {
        this.extent = extent;
        minimum = extent.getMinimumPoint();
        maximum = extent.getMaximumPoint();
    }

    protected Region getExtent() { return extent; }

    protected abstract BaseBlock getMaterial(int x, int y, int z, BaseBlock defaultMaterial);

    public int generate(EditSession editSession, Pattern pattern, boolean hollow) throws MaxChangedBlocksException {
        return new Call(editSession, pattern, hollow).run();
    }

    private final class Call extends ShellCallbacks {
        private final EditSession edit;
        private final Pattern pattern;
        private final boolean hollow;
        private Iterator<BlockVector3> iterator;
        private BlockVector3 position;

        Call(EditSession edit, Pattern pattern, boolean hollow) {
            this.edit = edit;
            this.pattern = pattern;
            this.hollow = hollow;
        }

        int run() throws MaxChangedBlocksException {
            return visit(minimum, maximum, hollow);
        }

        private BaseBlock material(BlockVector3 point) {
            return getMaterial(point.x(), point.y(), point.z(), pattern.applyBlock(point));
        }

        @Override protected int next(int[] frame, int slot) throws MaxChangedBlocksException {
            if (iterator == null) {
                if (hollow && cache == null) cache = new Object[frame[0]];
                iterator = getExtent().iterator();
            }
            boolean changed = false;
            if (slot != -1) {
                var block = hollow ? (BaseBlock) cache[slot] : material(position);
                changed = block != null && edit.setBlock(position, block);
            }
            if (!iterator.hasNext()) return changed ? 1 : 0;
            position = iterator.next();
            if (hollow) {
                frame[0] = position.x();
                frame[1] = position.y();
                frame[2] = position.z();
            }
            return changed ? 3 : 2;
        }

        @Override protected int sample(int[] frame, int count) {
            for (int i = 0; i < count; i++) {
                int index = i * 4;
                int slot = frame[index];
                if (cache[slot] == null) {
                    var point = BlockVector3.at(frame[index + 1], frame[index + 2], frame[index + 3]);
                    var block = material(point);
                    cache[slot] = block == null ? OUTSIDE : block;
                }
                if (cache[slot] == OUTSIDE) return i;
            }
            return count;
        }
    }
}
