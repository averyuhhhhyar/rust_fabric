// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.world.World;

/** Selection geometry and anchor access independent of player feedback. */
public interface RegionSelector {
    World getWorld();
    void setWorld(World world);
    boolean selectPrimary(BlockVector3 point, SelectorLimits limits);
    boolean selectSecondary(BlockVector3 point, SelectorLimits limits);
    BlockVector3 getPrimaryPosition() throws IncompleteRegionException;
    Region getRegion() throws IncompleteRegionException;
    Region getIncompleteRegion();
    boolean isDefined();
    void learnChanges();
    void clear();
    String getTypeName();

    @Deprecated
    default int getArea() { return (int) getVolume(); }

    @NonAbstractForCompatibility(delegateName = "getArea", delegateParams = {})
    default long getVolume() {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return getArea();
    }
}
