// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.function.mask.ExistingBlockMask;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.SolidBlockMask;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.SightLines;

/** A stateful WorldEdit sight trace. Only coordinates are computed in advance. */
public class TargetBlock {
    private final World world;
    private final int range;
    private final double spacing;
    private final double[] cursor;
    private final int[] cells = new int[16 * 3];
    private int index;
    private int count;
    private boolean exhausted;
    private BlockVector3 current;
    private BlockVector3 previous;
    private Mask stopMask;
    private Mask solidMask;

    public TargetBlock(Player player) { this(player, 300, 0.2); }

    public TargetBlock(Player player, int range, double spacing) {
        if (!Double.isFinite(spacing) || spacing <= 0) {
            throw new IllegalArgumentException("Sight step must be positive and finite");
        }
        this.world = player.getWorld();
        this.range = range;
        this.spacing = spacing;
        // Keep the JVM angle rounding and original order of player callbacks.
        var position = player.getLocation().toVector();
        double yaw = Math.toRadians((player.getLocation().getYaw() + 90.0) % 360);
        double pitch = Math.toRadians(-(double) player.getLocation().getPitch());
        double horizontal = spacing * Math.cos(pitch);
        var eye = position.add(0, 1.65, 0);
        cursor = new double[] { eye.x(), eye.y(), eye.z(),
            horizontal * Math.cos(yaw), spacing * Math.sin(pitch), horizontal * Math.sin(yaw), 0 };
        current = previous = eye.toBlockPoint();
        exhausted = range < 0;
        stopMask = new ExistingBlockMask(world);
        solidMask = new SolidBlockMask(world);
    }

    public void setStopMask(Mask mask) { stopMask = mask == null ? new ExistingBlockMask(world) : mask; }
    public void setSolidMask(Mask mask) { solidMask = mask == null ? new SolidBlockMask(world) : mask; }

    public Location getNextBlock() {
        while (index == Math.abs(count)) {
            count = SightLines.cells(cursor, cells, range, spacing);
            if (count == Integer.MIN_VALUE) throw new IllegalStateException("Invalid sight cursor");
            index = 0;
        }
        previous = current;
        int i = 3 * index++;
        current = BlockVector3.at(cells[i], cells[i + 1], cells[i + 2]);
        exhausted = count < 0 && index == -count;
        return exhausted ? null : new Location(world, current.toVector3());
    }

    public Location getPreviousBlock() { return new Location(world, previous.toVector3()); }
    public Location getCurrentBlock() { return exhausted ? null : new Location(world, current.toVector3()); }

    public Location getAnyTargetBlock() {
        Location last = null;
        while (getNextBlock() != null && !stopMask.test(current)) {
            last = getCurrentBlock();
            if (last.getBlockY() < world.getMinY() || last.getBlockY() > world.getMaxY()) return null;
        }
        Location hit = getCurrentBlock();
        return hit == null ? last : hit;
    }

    public Location getTargetBlock() {
        while (getNextBlock() != null && !stopMask.test(current)) {
            // A mask can change during its callback. Read it again for each cell.
        }
        return getCurrentBlock();
    }

    public Location getSolidTargetBlock() {
        while (getNextBlock() != null && !solidMask.test(current)) {
            // No world reads beyond the first accepted cell.
        }
        return getCurrentBlock();
    }

    public Location getAnyTargetBlockFace() {
        getAnyTargetBlock();
        Location hit = getCurrentBlock();
        if (hit == null) return new Location(world, current.toVector3(), Float.NaN, Float.NaN);
        return hit.setDirection(hit.toVector().subtract(getPreviousBlock().toVector()));
    }

    public Location getTargetBlockFace() {
        getTargetBlock();
        Location hit = getCurrentBlock();
        return hit == null ? null : hit.setDirection(hit.toVector().subtract(getPreviousBlock().toVector()));
    }
}
