// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;

public class ExtendingCuboidRegionSelector extends CuboidRegionSelector {
    public ExtendingCuboidRegionSelector() {}
    public ExtendingCuboidRegionSelector(World world) { super(world); }

    public ExtendingCuboidRegionSelector(RegionSelector previous) {
        super(previous);
        if (position1 != null && position2 != null) {
            position1 = region.getMinimumPoint();
            position2 = region.getMaximumPoint();
            region.setPos1(position1);
            region.setPos2(position2);
        }
    }

    public ExtendingCuboidRegionSelector(World world, BlockVector3 first, BlockVector3 second) {
        super(world, first, second);
        position1 = first.getMinimum(second);
        position2 = first.getMaximum(second);
    }

    @Override public boolean selectPrimary(BlockVector3 point, SelectorLimits limits) {
        if (point.equals(position1) && point.equals(position2)) return false;
        position1 = position2 = point;
        region.setPos1(point);
        region.setPos2(point);
        return true;
    }

    @Override public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        if (position1 == null || position2 == null) return selectPrimary(point, limits);
        if (region.contains(point)) return false;
        position1 = position1.getMinimum(point);
        position2 = position2.getMaximum(point);
        region.setPos1(position1);
        region.setPos2(position2);
        return true;
    }

    private void explain(Actor actor, LocalSession session, BlockVector3 point, String key) {
        actor.printInfo(TranslatableComponent.of(key, TextComponent.of(point.toString()),
            TextComponent.of(region.getVolume())));
        explainRegionAdjust(actor, session);
    }

    @Override public void explainPrimarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        explain(actor, session, point, "worldedit.selection.extend.explain.primary");
    }

    @Override public void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        explain(actor, session, point, "worldedit.selection.extend.explain.secondary");
    }
}
