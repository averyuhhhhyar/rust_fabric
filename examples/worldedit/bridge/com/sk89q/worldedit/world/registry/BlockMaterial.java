// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

/** Platform material information, independent of a particular placed block. */
public interface BlockMaterial {
    boolean isAir();
    boolean isLiquid();
    boolean isSolid();
    boolean isFullCube();
    boolean isOpaque();
    boolean isTranslucent();
    boolean isPowerSource();
    boolean isBurnable();
    boolean isFragileWhenPushed();
    boolean isUnpushable();
    boolean isTicksRandomly();
    boolean isToolRequired();
    boolean isReplacedDuringPlacement();
    boolean hasContainer();
    int getLightValue();
    float getHardness();
    float getResistance();
    float getSlipperiness();

    @Deprecated
    boolean isMovementBlocker();
}
