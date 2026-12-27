// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool.brush;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.GravityColumns;

public class GravityBrush implements Brush {
    private final Integer offset;

    public GravityBrush(Integer heightOffset) { offset = heightOffset; }

    @Override public void build(EditSession session, BlockVector3 center, Pattern material, double size)
            throws MaxChangedBlocksException {
        double reach = offset == null ? size : offset;
        double high = Math.min(center.y() + reach, session.getWorld().getMaxY());
        double low = Math.max(center.y() - reach, session.getWorld().getMinY());
        int height = GravityColumns.height(center.x(), center.z(), size, low, high);
        if (height < 0) throw new IllegalArgumentException("Gravity brush exceeds the supported volume");
        if (height == 0) return;

        var positions = new BlockVector3[height];
        var blocks = new BaseBlock[height];
        var occupied = new int[height];
        var output = new int[2 * height];
        for (double x = center.x() - size; x <= center.x() + size; x++) {
            for (double z = center.z() - size; z <= center.z() + size; z++) {
                // A setter may affect the next column. Never read ahead across that boundary.
                int count = 0;
                double y = low;
                for (int i = 0; i < height; i++, y++) {
                    positions[i] = BlockVector3.at(x, y, z);
                    blocks[i] = session.getFullBlock(positions[i]);
                    if (!blocks[i].getBlockType().getMaterial().isAir()) occupied[count++] = i;
                }
                if (count == 0 || count == height) continue;
                int writes = GravityColumns.compact(occupied, count, output);
                if (writes < 0) throw new IllegalStateException("Invalid gravity column");
                for (int i = 0; i < writes; i++) {
                    var target = positions[output[2 * i]];
                    int source = output[2 * i + 1];
                    if (source < 0) session.setBlock(target, BlockTypes.AIR.getDefaultState());
                    else session.setBlock(target, blocks[source]);
                }
            }
        }
    }
}
