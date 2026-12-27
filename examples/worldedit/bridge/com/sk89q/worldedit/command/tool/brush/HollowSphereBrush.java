// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool.brush;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockTypes;

public class HollowSphereBrush implements Brush {
    @Override public void build(EditSession session, BlockVector3 position, Pattern material, double size)
            throws MaxChangedBlocksException {
        var fill = material == null ? BlockTypes.COBBLESTONE.getDefaultState() : material;
        session.makeSphere(position, fill, size, size, size, false);
    }
}
