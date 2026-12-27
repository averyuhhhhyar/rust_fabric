// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.cui.CUIRegion;
import com.sk89q.worldedit.internal.cui.SelectionCylinderEvent;
import com.sk89q.worldedit.internal.cui.SelectionMinMaxEvent;
import com.sk89q.worldedit.internal.cui.SelectionPointEvent;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector2;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.CylinderRegion;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import java.text.NumberFormat;
import java.util.ArrayList;
import java.util.List;

public class CylinderRegionSelector implements RegionSelector, CUIRegion {
    protected static final transient NumberFormat NUMBER_FORMAT = NumberFormat.getInstance();
    protected transient CylinderRegion region;
    protected transient boolean selectedCenter;
    protected transient boolean selectedRadius;

    static {
        NUMBER_FORMAT.setMaximumFractionDigits(3);
    }

    public CylinderRegionSelector() { this((World) null); }
    public CylinderRegionSelector(World world) { region = new CylinderRegion(world); }

    public CylinderRegionSelector(World world, BlockVector2 center, Vector2 radius, int low, int high) {
        this(world);
        define(center, radius, low, high);
    }

    private void define(BlockVector2 center, Vector2 radius, int low, int high) {
        region.setCenter(center);
        region.setRadius(radius);
        region.setMinimumY(Math.min(low, high));
        region.setMaximumY(Math.max(low, high));
        selectedCenter = selectedRadius = true;
    }

    public CylinderRegionSelector(RegionSelector previous) {
        this(previous.getIncompleteRegion().getWorld());
        if (previous instanceof CylinderRegionSelector cylinder) {
            region = new CylinderRegion(cylinder.region);
            selectedCenter = cylinder.selectedCenter;
            selectedRadius = cylinder.selectedRadius;
            return;
        }
        try {
            var old = previous.getRegion();
            var low = old.getMinimumPoint();
            var high = old.getMaximumPoint();
            var center = low.add(high).divide(2).toBlockVector2();
            define(center, high.toBlockVector2().subtract(center).toVector2(), low.y(), high.y());
        } catch (IncompleteRegionException incomplete) {
            // Only the world transfers from an incomplete non-cylinder.
        }
    }

    @Override public World getWorld() { return region.getWorld(); }
    @Override public void setWorld(World world) { region.setWorld(world); }
    @Override public String getTypeName() { return "Cylinder"; }
    @Override public long getVolume() { return region.getVolume(); }
    @Override public boolean isDefined() { return selectedRadius; }
    @Override public CylinderRegion getIncompleteRegion() { return region; }
    @Override public void learnChanges() {}

    @Override public void clear() {
        region = new CylinderRegion(region.getWorld());
        selectedCenter = selectedRadius = false;
    }

    @Override public boolean selectPrimary(BlockVector3 point, SelectorLimits limits) {
        if (selectedCenter && !selectedRadius && point.equals(region.getCenter().toBlockPoint())) return false;
        region = new CylinderRegion(region.getWorld());
        region.setCenter(point.toBlockVector2());
        region.setY(point.y());
        selectedCenter = true;
        selectedRadius = false;
        return true;
    }

    @Override public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        // A second click before the center is consumed but does not define it.
        if (selectedCenter) {
            region.extendRadius(point.toVector3().subtract(region.getCenter()).toVector2().abs());
            region.setY(point.y());
            selectedRadius = true;
        }
        return true;
    }

    @Override public CylinderRegion getRegion() throws IncompleteRegionException {
        if (!isDefined()) throw new IncompleteRegionException();
        return region;
    }

    @Override public BlockVector3 getPrimaryPosition() throws IncompleteRegionException {
        if (!isDefined()) throw new IncompleteRegionException();
        return region.getCenter().toBlockPoint();
    }

    @Override public List<Component> getSelectionInfoLines() {
        var lines = new ArrayList<Component>();
        if (!region.getCenter().equals(Vector3.ZERO)) {
            lines.add(TranslatableComponent.of("worldedit.selection.cylinder.info.center",
                EllipsoidRegionSelector.centerLink(region.getCenter())));
        }
        if (!region.getRadius().equals(Vector2.ZERO)) {
            lines.add(TranslatableComponent.of("worldedit.selection.cylinder.info.radius",
                TextComponent.of(region.getRadius().toString())));
        }
        return lines;
    }

    @Override public void explainPrimarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        actor.printInfo(TranslatableComponent.of("worldedit.selection.cylinder.explain.primary",
            TextComponent.of(point.toString())));
        session.describeCUI(actor);
    }

    @Override public void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        if (!selectedCenter) {
            actor.printError(TranslatableComponent.of("worldedit.selection.cylinder.explain.secondary-missing"));
            return;
        }
        var format = (NumberFormat) NUMBER_FORMAT.clone();
        var size = region.getRadius();
        actor.printInfo(TranslatableComponent.of("worldedit.selection.cylinder.explain.secondary",
            TextComponent.of(format.format(size.x())), TextComponent.of(format.format(size.z())),
            TextComponent.of(region.getVolume())));
        session.describeCUI(actor);
    }

    @Override public void explainRegionAdjust(Actor actor, LocalSession session) { session.describeCUI(actor); }
    @Override public int getProtocolVersion() { return 1; }
    @Override public String getTypeID() { return "cylinder"; }
    @Override public String getLegacyTypeID() { return "cuboid"; }

    @Override public void describeCUI(LocalSession session, Actor actor) {
        session.dispatchCUIEvent(actor, new SelectionCylinderEvent(region.getCenter().toBlockPoint(), region.getRadius()));
        session.dispatchCUIEvent(actor, new SelectionMinMaxEvent(region.getMinimumY(), region.getMaximumY()));
    }

    @Override public void describeLegacyCUI(LocalSession session, Actor actor) {
        if (!isDefined()) return;
        session.dispatchCUIEvent(actor, new SelectionPointEvent(0, region.getMinimumPoint(), getVolume()));
        session.dispatchCUIEvent(actor, new SelectionPointEvent(1, region.getMaximumPoint(), getVolume()));
    }
}
