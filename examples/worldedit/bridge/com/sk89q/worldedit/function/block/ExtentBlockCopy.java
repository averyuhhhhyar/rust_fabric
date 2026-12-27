// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.block;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.internal.helper.MCDirections;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.world.block.BaseBlock;
import java.util.LinkedHashMap;
import java.util.Objects;
import org.enginehub.linbus.tree.LinByteTag;
import org.enginehub.linbus.tree.LinCompoundTag;

public class ExtentBlockCopy implements RegionFunction {
    private final Extent source;
    private final BlockVector3 from;
    private final Extent destination;
    private final BlockVector3 to;
    private final Transform transform;

    public ExtentBlockCopy(Extent source, BlockVector3 from, Extent destination, BlockVector3 to, Transform transform) {
        this.source = Objects.requireNonNull(source);
        this.from = Objects.requireNonNull(from);
        this.destination = Objects.requireNonNull(destination);
        this.to = Objects.requireNonNull(to);
        this.transform = Objects.requireNonNull(transform);
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        var block = source.getFullBlock(point);
        var target = transform.apply(point.subtract(from).toVector3()).toBlockPoint();
        return destination.setBlock(target.add(to), rotate(block));
    }

    private BaseBlock rotate(BaseBlock block) {
        var nbt = block.getNbt();
        if (nbt == null) return block;
        var tag = nbt.value().get("Rot");
        if (tag == null || !(tag.value() instanceof Number value)) return block;
        var facing = MCDirections.fromRotation(value.intValue()).toVector();
        var vector = transform.apply(facing).subtract(transform.apply(Vector3.ZERO)).normalize();
        var adjusted = Direction.findClosest(vector,
            Direction.Flag.CARDINAL | Direction.Flag.ORDINAL | Direction.Flag.SECONDARY_ORDINAL);
        if (adjusted == null) return block;
        var updated = new LinkedHashMap<>(nbt.value());
        updated.put("Rot", LinByteTag.of((byte) MCDirections.toRotation(adjusted)));
        return block.toBaseBlock(LinCompoundTag.of(updated));
    }
}
