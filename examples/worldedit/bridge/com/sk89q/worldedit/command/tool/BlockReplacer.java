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
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;

public class BlockReplacer implements DoubleActionBlockTool {
    private Pattern pattern;

    public BlockReplacer(Pattern pattern) { this.pattern = pattern; }

    @Override public boolean canUse(Actor actor) { return actor.hasPermission("worldedit.tool.replacer"); }

    @Override public boolean actPrimary(Platform platform, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        return ToolEdit.run(player, session, clicked,
            edit -> edit.setBlock(clicked.toVector().toBlockPoint(), pattern));
    }

    @Override public boolean actSecondary(Platform platform, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        var block = clicked.getExtent().getFullBlock(clicked.toVector().toBlockPoint());
        if (block != null) {
            pattern = block;
            player.printInfo(TranslatableComponent.of("worldedit.tool.repl.switched",
                block.getBlockType().getRichName()));
        }
        return true;
    }
}
