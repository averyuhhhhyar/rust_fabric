// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.function.generator.TreeGenerator;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.generation.TreeType;

public class TreePlanter implements BlockTool {
    private final TreeType tree;

    public TreePlanter(TreeType tree) { this.tree = tree; }

    @Override public boolean canUse(Actor actor) { return actor.hasPermission("worldedit.tool.tree"); }

    @Override
    public boolean actPrimary(Platform platform, LocalConfiguration config, Player player,
                              LocalSession session, Location clicked, Direction face) {
        try (var edit = BlockTool.createEditSession(player, session, clicked)) {
            try {
                if (!new TreeGenerator(edit, tree).apply(clicked.toVector().toBlockPoint())) {
                    player.printError(TranslatableComponent.of("worldedit.tool.tree.obstructed"));
                }
            } catch (MaxChangedBlocksException limit) {
                player.printError(TranslatableComponent.of("worldedit.tool.max-block-changes"));
            } catch (WorldEditException ignored) {
                // BlockTool consumes other checked generation failures.
            } finally {
                session.remember(edit);
            }
        }
        return true;
    }
}
