// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.block.BlockState;
import java.util.Arrays;
import java.util.HashMap;

/**
 * Retain original states on the caller's thread. A plugin can override
 * material queries, equality and hashing. They are observable in visit order,
 * even when earlier passes left the cells unchanged.
 */
public final class MorphBlocks {
    private final BlockState[] cells;
    private final HashMap<BlockState, Integer> faces = new HashMap<>();
    private Throwable failure;

    private MorphBlocks(int width) {
        cells = new BlockState[width * width * width];
    }

    private static boolean open(BlockState state) {
        return state.getBlockType().getMaterial().isLiquid() || state.getBlockType().getMaterial().isAir();
    }

    // Each row names the center and six original states. Replace the face
    // indices with running frequencies using the plugin's own equality.
    public static boolean sample(Object context, int[] rows, int signedCount) {
        var call = (MorphBlocks) context;
        boolean erode = signedCount > 0;
        try {
            for (int i = 0; i < Math.abs(signedCount) * 7; i += 7) {
                if (open(call.cells[rows[i]]) == erode) {
                    Arrays.fill(rows, i + 1, i + 7, 0);
                    continue;
                }
                call.faces.clear();
                for (int j = i + 1; j < i + 7; j++) {
                    var face = call.cells[rows[j]];
                    int count = 0;
                    if (open(face) == erode) {
                        count = call.faces.getOrDefault(face, 0) + 1;
                        call.faces.put(face, count);
                    }
                    rows[j] = count;
                }
            }
            return true;
        } catch (RuntimeException | Error failure) {
            call.failure = failure;
            return false;
        }
    }

    public static int apply(EditSession session, BlockVector3 center, double radius, int erode, int erodePasses,
            int dilate, int dilatePasses) throws MaxChangedBlocksException {
        int width = MorphPlan.width(radius, erodePasses, dilatePasses);
        if (width < 0) throw new NegativeArraySizeException();
        if (width == 0) throw new IllegalArgumentException("Morph exceeds the volume or pass limit");
        var call = new MorphBlocks(width);
        var lower = center.add(-width / 2, -width / 2, -width / 2);
        // Traverse in XYZ order but store in the same YZX layout as Rust.
        for (int x = 0; x < width; x++) {
            for (int y = 0; y < width; y++) {
                for (int z = 0; z < width; z++) {
                    call.cells[(y * width + z) * width + x] = session.getBlock(lower.add(x, y, z));
                }
            }
        }
        int[] rows = new int[7 * 256];
        rows[0] = erode;
        rows[1] = erodePasses;
        rows[2] = dilate;
        rows[3] = dilatePasses;
        int[] result = new int[call.cells.length];
        if (!MorphPlan.traverse(call, rows, result, radius)) {
            if (call.failure instanceof RuntimeException cause) throw cause;
            if (call.failure instanceof Error cause) throw cause;
            throw new IllegalArgumentException("Invalid morph buffer");
        }
        int affected = 0;
        // Forward all cells, including unchanged positions on the border.
        // A mask, listener or change limit can observe each attempt.
        for (int x = 0; x < width; x++) {
            for (int y = 0; y < width; y++) {
                for (int z = 0; z < width; z++) {
                    int slot = result[(y * width + z) * width + x];
                    if (session.setBlock(lower.add(x, y, z), call.cells[slot])) affected++;
                }
            }
        }
        return affected;
    }
}
