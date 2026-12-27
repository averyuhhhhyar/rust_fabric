// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;

public class NavigationWand implements DoubleActionTraceTool {
    private static final String THROUGH = "worldedit.navigation.thru.tool";
    private static final String JUMP = "worldedit.navigation.jumpto.tool";

    @Override public boolean canUse(Actor actor) {
        return actor.hasPermission(THROUGH) || actor.hasPermission(JUMP);
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session) {
        if (!player.hasPermission(THROUGH) || config.navigationWandMaxDistance <= 0) return false;
        if (!player.passThroughForwardWall(Math.max(1, config.navigationWandMaxDistance - 10))) {
            player.printError(TranslatableComponent.of("worldedit.thru.obstructed"));
        }
        return true;
    }

    @Override public boolean actSecondary(Platform server, LocalConfiguration config, Player player,
            LocalSession session) {
        if (!player.hasPermission(JUMP) || config.navigationWandMaxDistance <= 0) return false;
        var target = player.getSolidBlockTrace(config.navigationWandMaxDistance);
        if (target != null) player.findFreePosition(target);
        else player.printError(TranslatableComponent.of("worldedit.jumpto.none"));
        return true;
    }
}
