// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.RoundGeometry;

public class SphereRegionSelector extends EllipsoidRegionSelector {
    public SphereRegionSelector() {}
    public SphereRegionSelector(World world) { super(world); }
    public SphereRegionSelector(World world, BlockVector3 center, int radius) {
        super(world, center, uniform(radius));
    }

    public SphereRegionSelector(RegionSelector previous) {
        super(previous);
        if (selectedRadius) {
            var radius = region.getRadius();
            region.setRadius(uniform(Math.max(Math.max(radius.x(), radius.y()), radius.z())));
        }
    }

    private static Vector3 uniform(double radius) { return Vector3.at(radius, radius, radius); }

    @Override public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        if (!started) return false;
        var delta = point.toVector3().subtract(region.getCenter());
        region.setRadius(uniform(RoundGeometry.sphere(delta.x(), delta.y(), delta.z())));
        selectedRadius = true;
        return true;
    }

    @Override public void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        var radius = TextComponent.of(region.getRadius().x());
        actor.printInfo(isDefined() ? TranslatableComponent.of("worldedit.selection.sphere.explain.secondary-defined",
            radius, TextComponent.of(region.getVolume()))
            : TranslatableComponent.of("worldedit.selection.sphere.explain.secondary", radius));
        session.describeCUI(actor);
    }

    @Override public String getTypeName() { return "sphere"; }
}
