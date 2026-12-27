// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.collection;

import com.google.common.collect.Iterators;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.LocatedBlock;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import java.util.Collection;
import java.util.Iterator;
import java.util.Objects;

/** Every write contributes a position. Each iterator resolves its latest block when visited. */
public class LocatedBlockList implements Iterable<LocatedBlock> {
    private final BlockMap<BaseBlock> states = BlockMap.createForBaseBlock();
    private final PositionList order = PositionList.create(WorldEdit.getInstance().getConfiguration().extendedYLimit);

    public LocatedBlockList() {}

    @SuppressWarnings("this-escape") // The collection constructor invokes callers' add overrides.
    public LocatedBlockList(Collection<? extends LocatedBlock> blocks) {
        for (var block : blocks) add(block.location(), block.block());
    }

    public void add(LocatedBlock entry) {
        Objects.requireNonNull(entry);
        add(entry.location(), entry.block());
    }

    public <B extends BlockStateHolder<B>> void add(BlockVector3 location, B value) {
        states.put(location, value.toBaseBlock());
        order.add(location);
    }

    public boolean containsLocation(BlockVector3 location) { return states.containsKey(location); }
    public BaseBlock get(BlockVector3 location) { return states.get(location); }
    public int size() { return order.size(); }

    public void clear() {
        states.clear();
        order.clear();
    }

    @Override public Iterator<LocatedBlock> iterator() { return entries(order.iterator()); }
    public Iterator<LocatedBlock> reverseIterator() { return entries(order.reverseIterator()); }

    private Iterator<LocatedBlock> entries(Iterator<BlockVector3> positions) {
        return Iterators.transform(positions, point -> new LocatedBlock(point, states.get(point)));
    }
}
