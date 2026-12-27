// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.operation;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.util.LocatedBlock;
import java.util.Objects;

public class SetLocatedBlocks implements Operation {
    private final Extent target;
    private final Iterable<LocatedBlock> entries;

    public SetLocatedBlocks(Extent target, Iterable<LocatedBlock> entries) {
        this.target = Objects.requireNonNull(target);
        this.entries = Objects.requireNonNull(entries);
    }

    @Override public Operation resume(RunContext run) throws WorldEditException {
        for (var entry : entries) target.setBlock(entry.location(), entry.block());
        return null;
    }

    @Override public void cancel() {}
}
