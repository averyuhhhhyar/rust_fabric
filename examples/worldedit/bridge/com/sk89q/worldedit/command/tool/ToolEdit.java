// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.util.Location;

@FunctionalInterface
interface ToolEdit {
    void apply(EditSession edit) throws MaxChangedBlocksException;

    static boolean run(Player player, LocalSession session, Location clicked, ToolEdit action) {
        var bag = session.getBlockBag(player);
        try (var edit = clicked == null ? session.createEditSession(player)
                : BlockTool.createEditSession(player, session, clicked)) {
            try {
                edit.disableBuffering();
                action.apply(edit);
            } catch (MaxChangedBlocksException ignored) {
                // Stock consumes the action even when the edit limit has been reached.
            } finally {
                session.remember(edit);
            }
        } finally {
            if (bag != null) bag.flushChanges();
        }
        return true;
    }
}
