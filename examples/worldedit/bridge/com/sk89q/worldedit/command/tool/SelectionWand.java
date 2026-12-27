// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.permission.ActorSelectorLimits;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;

public class SelectionWand implements DoubleActionBlockTool {
    @Override public boolean canUse(Actor actor) { return actor.hasPermission("worldedit.selection.pos"); }

    @Override public boolean actSecondary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        var selector = session.getRegionSelector(BlockTool.requireWorld(clicked));
        var point = clicked.toVector().toBlockPoint();
        if (selector.selectPrimary(point, ActorSelectorLimits.forActor(player))) {
            selector.explainPrimarySelection(player, session, point);
        }
        return true;
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        var selector = session.getRegionSelector(BlockTool.requireWorld(clicked));
        var point = clicked.toVector().toBlockPoint();
        if (selector.selectSecondary(point, ActorSelectorLimits.forActor(player))) {
            selector.explainSecondarySelection(player, session, point);
        }
        return true;
    }
}
