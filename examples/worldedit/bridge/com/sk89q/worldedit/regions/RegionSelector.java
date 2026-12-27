// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.world.World;
import java.util.ArrayList;
import java.util.List;

/** Selection geometry and player feedback for the active session. */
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

    void explainPrimarySelection(Actor actor, LocalSession session, BlockVector3 point);
    void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point);
    void explainRegionAdjust(Actor actor, LocalSession session);

    @Deprecated
    default List<String> getInformationLines() { return new ArrayList<>(); }

    default List<Component> getSelectionInfoLines() {
        var result = new ArrayList<Component>();
        for (var line : getInformationLines()) result.add(TextComponent.of(line, TextColor.LIGHT_PURPLE));
        return result;
    }
}
