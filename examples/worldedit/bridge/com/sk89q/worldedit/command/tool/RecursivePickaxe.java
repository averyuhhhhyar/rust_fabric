// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;

public class RecursivePickaxe implements BlockTool {
    private final double range;

    public RecursivePickaxe(double range) {
        this.range = range;
    }

    @Override public boolean canUse(Actor actor) {
        return actor.hasPermission("worldedit.superpickaxe.recursive");
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        return Mining.RECURSIVE.apply(server, config, player, session, clicked, range, null);
    }
}
