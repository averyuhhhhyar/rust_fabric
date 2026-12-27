// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.history.changeset;

import com.sk89q.worldedit.history.change.BlockChange;
import com.sk89q.worldedit.history.change.Change;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.collection.BlockMap;
import com.sk89q.worldedit.world.block.BaseBlock;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;

/** Rust-backed BlockMap keeps numbered states compact and preserves tagged JVM values. */
public class BlockOptimizedHistory extends ArrayListHistory {
    private final BlockMap<BaseBlock> previous = BlockMap.createForBaseBlock();
    private final BlockMap<BaseBlock> current = BlockMap.createForBaseBlock();
    private final List<BlockVector3> firstWrites = new ArrayList<>();
    private final List<BlockVector3> writes = new ArrayList<>();

    @Override public void add(Change change) {
        Objects.requireNonNull(change);
        if (!isRecordingChanges()) return;
        if (change instanceof BlockChange block) {
            var p = block.position();
            // Undo restores each distinct position once. Redo visits every write in
            // insertion order, even repeated writes, using the last value for each.
            if (previous.putIfAbsent(p, block.previous()) == null) firstWrites.add(p);
            current.put(p, block.current());
            writes.add(p);
        } else {
            super.add(change);
        }
    }

    @Override public int size() { return super.size() + firstWrites.size(); }

    @Override public Iterator<Change> backwardIterator() {
        return appendBlocks(super.backwardIterator(), firstWrites.reversed().iterator(), previous);
    }

    @Override public Iterator<Change> forwardIterator() {
        return appendBlocks(super.forwardIterator(), writes.iterator(), current);
    }

    private static Iterator<Change> appendBlocks(Iterator<Change> changes, Iterator<BlockVector3> order,
                                                   BlockMap<BaseBlock> values) {
        return new Iterator<>() {
            @Override public boolean hasNext() { return changes.hasNext() || order.hasNext(); }

            @Override public Change next() {
                if (changes.hasNext()) return changes.next();
                var point = order.next();
                var block = values.get(point);
                return new BlockChange(point, block, block);
            }
        };
    }
}
