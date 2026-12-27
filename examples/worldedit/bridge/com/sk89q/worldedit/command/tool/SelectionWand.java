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
import com.sk89q.worldedit.world.World;

public class SelectionWand implements DoubleActionBlockTool {
    @Override public boolean canUse(Actor actor) { return actor.hasPermission("worldedit.selection.pos"); }

    @Override public boolean actSecondary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        return select(player, session, BlockTool.requireWorld(clicked), clicked, true);
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        return select(player, session, BlockTool.requireWorld(clicked), clicked, false);
    }

    static boolean select(Player player, LocalSession session, World world, Location target, boolean primary) {
        var selector = session.getRegionSelector(world);
        var point = target.toVector().toBlockPoint();
        var limits = ActorSelectorLimits.forActor(player);
        if (primary) {
            if (selector.selectPrimary(point, limits)) selector.explainPrimarySelection(player, session, point);
        } else if (selector.selectSecondary(point, limits)) {
            selector.explainSecondarySelection(player, session, point);
        }
        return true;
    }
}
