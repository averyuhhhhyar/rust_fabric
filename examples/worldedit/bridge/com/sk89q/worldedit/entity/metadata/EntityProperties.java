// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.entity.metadata;

/** Capabilities exposed by a platform's live entity facet. */
public interface EntityProperties {
    boolean isPlayerDerived();
    boolean isProjectile();
    boolean isItem();
    boolean isFallingBlock();
    boolean isPainting();
    boolean isItemFrame();
    boolean isBoat();
    boolean isMinecart();
    boolean isTNT();
    boolean isExperienceOrb();
    boolean isLiving();
    boolean isAnimal();
    boolean isAmbient();
    boolean isNPC();
    boolean isGolem();
    boolean isTamed();
    boolean isTagged();
    boolean isArmorStand();
    boolean isPasteable();
    boolean isWaterCreature();
}
