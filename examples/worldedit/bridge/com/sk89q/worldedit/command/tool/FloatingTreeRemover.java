// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockCategories;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.TreeWalk;
import java.util.ArrayDeque;
import java.util.HashSet;
import java.util.Set;

public class FloatingTreeRemover implements BlockTool {
    private static final class Geometry {
        static final int[] STEPS = new int[18];
        static final int RANGE_SQUARED = TreeWalk.layout(STEPS);

        static {
            if (RANGE_SQUARED <= 0) throw new IllegalStateException("Missing tree traversal layout");
        }
    }

    @Override public boolean canUse(Actor actor) {
        return actor.hasPermission("worldedit.tool.deltree");
    }

    private static boolean tree(BlockType type) {
        return BlockCategories.LEAVES.contains(type) || BlockCategories.LOGS.contains(type)
            || type == BlockTypes.RED_MUSHROOM_BLOCK || type == BlockTypes.BROWN_MUSHROOM_BLOCK
            || type == BlockTypes.MUSHROOM_STEM || type == BlockTypes.VINE;
    }

    @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        var world = BlockTool.requireWorld(clicked);
        var origin = clicked.toVector().toBlockPoint();
        if (!tree(world.getBlock(origin).getBlockType())) {
            player.printError(TranslatableComponent.of("worldedit.tool.deltree.not-tree"));
            return true;
        }
        try (var edit = BlockTool.createEditSession(player, session, clicked)) {
            try {
                var seen = floating(world, origin);
                if (seen == null) {
                    player.printError(TranslatableComponent.of("worldedit.tool.deltree.not-floating"));
                } else {
                    for (var pos : seen) {
                        if (tree(edit.getBlock(pos).getBlockType())) edit.setBlock(pos, BlockTypes.AIR.getDefaultState());
                    }
                }
            } catch (MaxChangedBlocksException limit) {
                player.printError(TranslatableComponent.of("worldedit.tool.max-block-changes"));
            } finally {
                session.remember(edit);
            }
        }
        return true;
    }

    // Preserve the public world's read order. Include air and snow in this
    // HashSet, since their buckets can change which edits fit under a limit.
    private static Set<BlockVector3> floating(World world, BlockVector3 origin) {
        var queue = new ArrayDeque<BlockVector3>();
        var seen = new HashSet<BlockVector3>();
        queue.add(origin);
        seen.add(origin);
        var steps = Geometry.STEPS;
        while (!queue.isEmpty()) {
            var point = queue.remove();
            for (int i = 0; i < steps.length; i += 3) {
                var next = point.add(steps[i], steps[i + 1], steps[i + 2]);
                if (origin.distanceSq(next) > Geometry.RANGE_SQUARED || !seen.add(next)) continue;
                var type = world.getBlock(next).getBlockType();
                if (type.getMaterial().isAir() || type == BlockTypes.SNOW) continue;
                if (tree(type)) {
                    queue.add(next);
                } else {
                    var from = world.getBlock(point).getBlockType();
                    if (!BlockCategories.LEAVES.contains(from) && from != BlockTypes.VINE) return null;
                }
            }
        }
        return seen;
    }
}
