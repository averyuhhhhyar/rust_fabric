// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.shape;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.internal.expression.ExpressionEnvironment;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.ScaleAndTranslateTransform;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.world.registry.LegacyMapper;

/** Resolve Rust expression queries against the caller's live extent. */
public class WorldEditExpressionEnvironment implements ExpressionEnvironment {
    private final Extent extent;
    private final Transform transform;
    private Vector3 current = Vector3.ZERO;

    public WorldEditExpressionEnvironment(Extent extent, Transform transform) {
        this.extent = extent;
        this.transform = transform;
    }

    /** @deprecated Supply a {@link ScaleAndTranslateTransform} directly. */
    @Deprecated
    public WorldEditExpressionEnvironment(Extent extent, Vector3 unit, Vector3 zero) {
        this(extent, new ScaleAndTranslateTransform(zero, unit));
    }

    public void setCurrentBlock(Vector3 current) { this.current = current; }

    public BlockVector3 toWorld(double x, double y, double z) {
        return transform.apply(Vector3.at(x, y, z)).add(0.5, 0.5, 0.5).toBlockPoint();
    }

    public Vector3 toWorldRel(double x, double y, double z) {
        return current.add(x, y, z);
    }

    private int read(BlockVector3 position, int component) {
        var mapper = LegacyMapper.getInstance();
        int[] pair = mapper.getLegacyFromBlock(extent.getBlock(position).toImmutableState());
        return pair == null ? -1 : pair[component];
    }

    @Override public int getBlockType(double x, double y, double z) {
        return read(toWorld(x, y, z), 0);
    }

    @Override public int getBlockData(double x, double y, double z) {
        return read(toWorld(x, y, z), 1);
    }

    @Override public int getBlockTypeAbs(double x, double y, double z) {
        return read(BlockVector3.at(x, y, z), 0);
    }

    @Override public int getBlockDataAbs(double x, double y, double z) {
        return read(BlockVector3.at(x, y, z), 1);
    }

    @Override public int getBlockTypeRel(double x, double y, double z) {
        return read(toWorldRel(x, y, z).toBlockPoint(), 0);
    }

    @Override public int getBlockDataRel(double x, double y, double z) {
        return read(toWorldRel(x, y, z).toBlockPoint(), 1);
    }
}
