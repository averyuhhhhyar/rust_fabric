// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.util.collection.BlockMap;

public class MaskMemoizer2D extends AbstractMask2D implements AutoCloseable {
    private final BlockMap<Boolean> cache = BlockMap.create();
    private final Mask2D delegate;

    public MaskMemoizer2D(Mask2D mask) { delegate = mask; }

    @Override
    public boolean test(BlockVector2 vector) {
        return cache.computeIfAbsent(vector.toBlockVector3(), ignored -> delegate.test(vector));
    }

    public void clear() { cache.clear(); }
    @Override public void close() { clear(); }
}
