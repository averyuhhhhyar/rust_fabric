// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool.brush;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockTypes;

public class CylinderBrush implements Brush {
    private final int height;

    public CylinderBrush(int height) { this.height = height; }

    @Override public void build(EditSession session, BlockVector3 position, Pattern material, double size)
            throws MaxChangedBlocksException {
        var fill = material == null ? BlockTypes.COBBLESTONE.getDefaultState() : material;
        session.makeCylinder(position, fill, size, size, height, true);
    }
}
