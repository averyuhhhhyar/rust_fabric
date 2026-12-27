// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.MiningPlan;
import java.util.Arrays;

enum Mining {
    AREA, RECURSIVE, FILL;

    @FunctionalInterface
    private interface Step {
        boolean visit(BlockVector3 pos) throws MaxChangedBlocksException;
    }

    @SuppressWarnings("deprecation")
    boolean apply(Platform server, LocalConfiguration config, Player player, LocalSession session,
            Location clicked, double range, Pattern pattern) {
        var world = BlockTool.requireWorld(clicked);
        var origin = clicked.toVector().toBlockPoint();
        var initial = world.getBlock(origin).getBlockType();
        if (initial.getMaterial().isAir() || (initial == BlockTypes.BEDROCK && !player.canDestroyBedrock())) {
            return this == FILL;
        }
        try (var edit = BlockTool.createEditSession(player, session, clicked)) {
            if (this != FILL) edit.getSurvivalExtent().setToolUse(config.superPickaxeManyDrop);
            try {
                if (range < 0 && this != RECURSIVE) return true;
                int width = MiningPlan.width(range);
                if (width == 0) throw new IllegalArgumentException("Invalid mining radius: " + range);
                Step step = pos -> {
                    if (edit.getBlock(pos).getBlockType() != initial) return false;
                    if (this == FILL) {
                        edit.setBlock(pos, pattern.applyBlock(pos));
                    } else {
                        edit.setBlock(pos, BlockTypes.AIR.getDefaultState());
                        world.queueBlockBreakEffect(server, pos, initial, origin.distanceSq(pos));
                    }
                    return true;
                };
                if (this == AREA) area(origin, width / 2, step);
                else connected(origin, range, width, step);
            } catch (MaxChangedBlocksException limit) {
                player.printError(TranslatableComponent.of("worldedit.tool.max-block-changes"));
            } finally {
                session.remember(edit);
            }
        }
        return true;
    }

    private static void area(BlockVector3 origin, int reach, Step step) throws MaxChangedBlocksException {
        for (int x = -reach; x <= reach; x++) {
            for (int y = -reach; y <= reach; y++) {
                for (int z = -reach; z <= reach; z++) {
                    step.visit(origin.add(x, y, z));
                }
            }
        }
    }

    // A callback can mutate the next block. Keep only immutable geometry in
    // the native plan, with one cursor byte per cell and one byte per parent.
    private static void connected(BlockVector3 origin, double range, int width, Step step)
            throws MaxChangedBlocksException {
        final int fresh = 64;
        int[] offsets = new int[6];
        byte[] edges = new byte[width * width * width];
        if (!MiningPlan.graph(range, edges, offsets)) throw new IllegalStateException("Invalid mining plan");
        byte[] path = new byte[Math.min(128, edges.length)];
        int depth = 0;
        int mid = width / 2;
        int slot = edges.length / 2;
        while (true) {
            if ((edges[slot] & fresh) != 0) {
                edges[slot] &= ~fresh;
                int row = slot / width;
                if (!step.visit(origin.add(slot % width - mid, row / width - mid, row % width - mid))) {
                    edges[slot] = 0;
                }
            }
            int remaining = edges[slot];
            if (remaining == 0) {
                if (depth == 0) return;
                slot -= offsets[path[--depth]];
                continue;
            }
            int dir = Integer.numberOfTrailingZeros(remaining);
            edges[slot] = (byte) (remaining & (remaining - 1));
            int next = slot + offsets[dir];
            if ((edges[next] & fresh) == 0) continue;
            if (depth == path.length) path = Arrays.copyOf(path, Math.min(edges.length, depth * 2));
            path[depth++] = (byte) dir;
            slot = next;
        }
    }
}
