// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Platform;

public class DistanceWand extends BrushTool implements DoubleActionTraceTool {
    public DistanceWand() { super("worldedit.selection.pos"); }

    @Override public boolean actSecondary(Platform platform, LocalConfiguration config,
            Player player, LocalSession session) {
        var target = traceTarget(player);
        return target == null || SelectionWand.select(player, session, player.getWorld(), target, true);
    }

    @Override public boolean actPrimary(Platform platform, LocalConfiguration config,
            Player player, LocalSession session) {
        var target = traceTarget(player);
        return target == null || SelectionWand.select(player, session, player.getWorld(), target, false);
    }
}
