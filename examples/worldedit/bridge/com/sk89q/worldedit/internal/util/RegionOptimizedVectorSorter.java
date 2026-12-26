// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.util;

import com.sk89q.worldedit.math.BlockVector3;
import dev.rustfabric.worldedit.VectorSort;
import java.lang.foreign.Arena;
import java.util.List;
import java.util.concurrent.ExecutionException;

import static java.lang.foreign.ValueLayout.JAVA_INT;

/** Reorder the original records using one stable Rust permutation. */
public class RegionOptimizedVectorSorter {
    static int PARALLELISM_THRESHOLD =
        Runtime.getRuntime().availableProcessors() == 1 ? Integer.MAX_VALUE : 200_000;

    private RegionOptimizedVectorSorter() {}

    public static void sort(List<BlockVector3> vectors) {
        sort(vectors.size() >= PARALLELISM_THRESHOLD, vectors);
    }

    private static void checkInterrupted(boolean parallel) {
        if (parallel && Thread.currentThread().isInterrupted()) {
            throw new IllegalStateException(new InterruptedException());
        }
    }

    /** Both overloads use the same serial Rust sorter. */
    public static void sort(boolean parallel, List<BlockVector3> vectors) {
        int size = vectors.size();
        if (size < 2) return;
        var source = vectors.toArray(new BlockVector3[0]);
        // Upstream a failed worker can race an interrupt in Future.get().
        // Prefer an existing interrupt before inspecting individual points.
        checkInterrupted(parallel);
        try (var arena = Arena.ofConfined()) {
            var x = arena.allocate(JAVA_INT, size);
            var y = arena.allocate(JAVA_INT, size);
            var z = arena.allocate(JAVA_INT, size);
            var order = arena.allocate(JAVA_INT, size);
            try {
                for (int i = 0; i < size; i++) {
                    var point = source[i];
                    x.setAtIndex(JAVA_INT, i, point.x());
                    y.setAtIndex(JAVA_INT, i, point.y());
                    z.setAtIndex(JAVA_INT, i, point.z());
                }
            } catch (NullPointerException failure) {
                if (parallel) throw new RuntimeException(new ExecutionException(failure));
                throw failure;
            }
            if (!VectorSort.sortSegments(x.asReadOnly(), y.asReadOnly(), z.asReadOnly(), order)) {
                throw new IllegalArgumentException("Inconsistent vector sort lengths");
            }
            // Native work is synchronous. Leave the list untouched on interruption.
            checkInterrupted(parallel);
            var iterator = vectors.listIterator();
            for (int i = 0; i < size; i++) {
                iterator.next();
                iterator.set(source[order.getAtIndex(JAVA_INT, i)]);
            }
        }
    }
}
