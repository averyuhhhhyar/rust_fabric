// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;

public class StackTool implements BlockTool {
    private final int range;
    private final Mask mask;

    public StackTool(int range, Mask mask) {
        this.range = range;
        this.mask = mask;
    }

    @Override public boolean canUse(Actor actor) {
        return actor.hasPermission("worldedit.tool.stack");
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        if (face == null) return false;
        var bag = session.getBlockBag(player);
        try (var edit = BlockTool.createEditSession(player, session, clicked)) {
            var point = clicked.toVector().toBlockPoint();
            var source = edit.getFullBlock(point);
            try {
                edit.disableBuffering();
                for (int i = 0; i < range; i++) {
                    point = point.add(face.toBlockVector());
                    if (!mask.test(point)) break;
                    edit.setBlock(point, source);
                }
            } catch (MaxChangedBlocksException limit) {
                // StackTool stops silently and remembers the accepted prefix.
            } finally {
                session.remember(edit);
            }
        } finally {
            if (bag != null) bag.flushChanges();
        }
        return true;
    }
}
