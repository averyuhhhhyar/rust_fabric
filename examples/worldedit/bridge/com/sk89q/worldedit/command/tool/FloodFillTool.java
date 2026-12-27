// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;

public class FloodFillTool implements BlockTool {
    private final int range;
    private final Pattern pattern;

    public FloodFillTool(int range, Pattern pattern) {
        this.range = range;
        this.pattern = pattern;
    }

    @Override public boolean canUse(Actor actor) {
        return actor.hasPermission("worldedit.tool.flood-fill");
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        return Mining.FILL.apply(server, config, player, session, clicked, range, pattern);
    }
}
