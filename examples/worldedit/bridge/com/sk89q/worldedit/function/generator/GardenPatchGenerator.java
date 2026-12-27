// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.generator;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockTypes;
import dev.rustfabric.worldedit.GardenRows;
import java.util.ArrayDeque;
import java.util.Random;

public class GardenPatchGenerator implements RegionFunction {
    private final Random random = new Random();
    private final EditSession session;
    private final Pattern leaves = BlockTypes.OAK_LEAVES.getDefaultState()
        .with(BlockTypes.OAK_LEAVES.getProperty("persistent"), true);
    private Pattern plant = getPumpkinPattern();
    private int affected;

    public GardenPatchGenerator(EditSession session) { this.session = session; }
    public static Pattern getPumpkinPattern() { return BlockTypes.PUMPKIN.getDefaultState(); }
    public static Pattern getMelonPattern() { return BlockTypes.MELON.getDefaultState(); }
    public Pattern getPlant() { return plant; }
    public void setPlant(Pattern plant) { this.plant = plant; }
    public int getAffected() { return affected; }

    /** The Rust command and public generator use the same four vines and twelve branch choices. */
    private static final class Layout {
        static final BlockVector3[] OFFSETS = new BlockVector3[4 + 12 * 3];
        static final int REACH;
        static {
            int[] data = new int[OFFSETS.length * 3];
            REACH = GardenRows.layout(data);
            if (REACH <= 0) throw new IllegalStateException("Invalid garden layout");
            for (int i = 0; i < OFFSETS.length; i++) {
                OFFSETS[i] = BlockVector3.at(data[3 * i], data[3 * i + 1], data[3 * i + 2]);
            }
        }
    }

    private boolean air(BlockVector3 point) {
        return session.getBlock(point).getBlockType().getMaterial().isAir();
    }

    private void place(BlockVector3 point, Pattern pattern) throws MaxChangedBlocksException {
        if (air(point)) session.setBlock(point, pattern);
    }

    private record Branch(BlockVector3 log, BlockVector3 fruit) {}

    private void vine(BlockVector3 base, BlockVector3 point) throws MaxChangedBlocksException {
        // Defer logs and fruit until the tip. Each pattern callback can alter later reads.
        var branches = new ArrayDeque<Branch>();
        while (point.distance(base) <= Layout.REACH && air(point)) {
            // Rejected edits may leave the same air position available indefinitely.
            if (branches.size() == 1024) throw new IllegalStateException("Excessive vine length");
            for (int drop = 1; drop <= 2; drop++) {
                var next = point.add(0, -drop, 0);
                if (!air(next)) break;
                point = next;
            }
            place(point, leaves);
            affected++;
            int choice = 4 + 3 * (3 * random.nextInt(4) + random.nextInt(3));
            branches.push(new Branch(point.add(Layout.OFFSETS[choice + 1]), point.add(Layout.OFFSETS[choice + 2])));
            if (!random.nextBoolean()) break;
            point = point.add(Layout.OFFSETS[choice]);
        }
        while (!branches.isEmpty()) {
            var branch = branches.pop();
            if (random.nextBoolean()) {
                place(branch.log, BlockTypes.OAK_LOG.getDefaultState());
                affected++;
            }
            place(branch.fruit, plant.applyBlock(branch.fruit));
            affected++;
        }
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        var base = air(point) ? point : point.add(0, 1, 0);
        if (!session.getBlock(base.add(0, -1, 0)).getBlockType().equals(BlockTypes.GRASS_BLOCK)) return false;
        var starts = Layout.OFFSETS;
        place(base, leaves);
        for (int i = 0; i < 4; i++) vine(base, base.add(starts[i]));
        return true;
    }
}
