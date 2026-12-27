// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.collection.BlockMap;

public class MaskMemoizer extends AbstractMask implements AutoCloseable {
    private final BlockMap<Boolean> cache = BlockMap.create();
    private final Mask delegate;

    public MaskMemoizer(Mask mask) { delegate = mask; }

    @Override
    public boolean test(BlockVector3 vector) {
        return cache.computeIfAbsent(vector, delegate::test);
    }

    public void clear() { cache.clear(); }
    @Override public void close() { clear(); }

    @Override
    public Mask2D toMask2D() { return new MaskMemoizer2D(delegate.toMask2D()); }
}
