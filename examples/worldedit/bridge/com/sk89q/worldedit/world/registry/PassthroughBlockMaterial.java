// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

/** Delegate all queries to the platform material, using conservative defaults for unknown types. */
public class PassthroughBlockMaterial implements BlockMaterial {
    private static final SimpleBlockMaterial UNKNOWN = new SimpleBlockMaterial();
    static {
        UNKNOWN.setFullCube(true);
        UNKNOWN.setOpaque(true);
        UNKNOWN.setSolid(true);
        UNKNOWN.setTicksRandomly(true);
        UNKNOWN.setMovementBlocker(true);
        UNKNOWN.setBurnable(true);
        UNKNOWN.setToolRequired(true);
    }

    private final BlockMaterial delegate;

    public PassthroughBlockMaterial(BlockMaterial material) {
        delegate = material == null ? UNKNOWN : material;
    }

    @Override public boolean isAir() { return delegate.isAir(); }
    @Override public boolean isFullCube() { return delegate.isFullCube(); }
    @Override public boolean isOpaque() { return delegate.isOpaque(); }
    @Override public boolean isPowerSource() { return delegate.isPowerSource(); }
    @Override public boolean isLiquid() { return delegate.isLiquid(); }
    @Override public boolean isSolid() { return delegate.isSolid(); }
    @Override public boolean isFragileWhenPushed() { return delegate.isFragileWhenPushed(); }
    @Override public boolean isUnpushable() { return delegate.isUnpushable(); }
    @Override public boolean isTicksRandomly() { return delegate.isTicksRandomly(); }
    @Deprecated @Override public boolean isMovementBlocker() { return delegate.isMovementBlocker(); }
    @Override public boolean isBurnable() { return delegate.isBurnable(); }
    @Override public boolean isToolRequired() { return delegate.isToolRequired(); }
    @Override public boolean isReplacedDuringPlacement() { return delegate.isReplacedDuringPlacement(); }
    @Override public boolean isTranslucent() { return delegate.isTranslucent(); }
    @Override public boolean hasContainer() { return delegate.hasContainer(); }
    @Override public int getLightValue() { return delegate.getLightValue(); }
    @Override public float getHardness() { return delegate.getHardness(); }
    @Override public float getResistance() { return delegate.getResistance(); }
    @Override public float getSlipperiness() { return delegate.getSlipperiness(); }
}
