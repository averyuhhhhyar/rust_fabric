// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BlockTypes;

public class SinglePickaxe implements BlockTool {
    @Override public boolean canUse(Actor actor) { return actor.hasPermission("worldedit.superpickaxe"); }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        var world = BlockTool.requireWorld(clicked);
        var position = clicked.toVector().toBlockPoint();
        if (world.getBlock(position).getBlockType() == BlockTypes.BEDROCK && !player.canDestroyBedrock()) {
            return false;
        }
        try (var edit = BlockTool.createEditSession(player, session, clicked)) {
            edit.getSurvivalExtent().setToolUse(config.superPickaxeDrop);
            edit.setBlock(position, BlockTypes.AIR.getDefaultState());
        } catch (MaxChangedBlocksException limit) {
            player.printError(TranslatableComponent.of("worldedit.tool.max-block-changes"));
        }
        return true;
    }
}
