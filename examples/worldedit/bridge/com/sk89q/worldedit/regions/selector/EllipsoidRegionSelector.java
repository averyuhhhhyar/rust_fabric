// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.cui.CUIRegion;
import com.sk89q.worldedit.internal.cui.SelectionEllipsoidPointEvent;
import com.sk89q.worldedit.internal.cui.SelectionPointEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.regions.EllipsoidRegion;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.world.World;
import java.util.ArrayList;
import java.util.List;

public class EllipsoidRegionSelector implements RegionSelector, CUIRegion {
    protected transient EllipsoidRegion region;
    protected transient boolean started;
    protected transient boolean selectedRadius;

    public EllipsoidRegionSelector() { this((World) null); }
    public EllipsoidRegionSelector(World world) {
        region = new EllipsoidRegion(world, BlockVector3.ZERO, Vector3.ZERO);
    }

    public EllipsoidRegionSelector(World world, BlockVector3 center, Vector3 radius) {
        region = new EllipsoidRegion(world, center, radius);
        started = selectedRadius = true;
    }

    public EllipsoidRegionSelector(RegionSelector previous) {
        this(previous.getIncompleteRegion().getWorld());
        if (previous instanceof EllipsoidRegionSelector other) {
            region = new EllipsoidRegion(other.getIncompleteRegion());
            started = other.started;
            selectedRadius = other.selectedRadius;
            return;
        }
        try {
            var old = previous.getRegion();
            var low = old.getMinimumPoint();
            var high = old.getMaximumPoint();
            var center = low.add(high).divide(2);
            region.setCenter(center);
            region.setRadius(high.subtract(center).toVector3());
            started = selectedRadius = true;
        } catch (IncompleteRegionException incomplete) {
            // Only the world transfers from an incomplete non-ellipsoid.
        }
    }

    @Override public World getWorld() { return region.getWorld(); }
    @Override public void setWorld(World world) { region.setWorld(world); }
    @Override public String getTypeName() { return "ellipsoid"; }
    @Override public long getVolume() { return region.getVolume(); }
    @Override public boolean isDefined() { return selectedRadius; }
    @Override public EllipsoidRegion getIncompleteRegion() { return region; }
    @Override public void learnChanges() {}

    @Override public void clear() {
        region.setCenter(BlockVector3.ZERO);
        region.setRadius(Vector3.ZERO);
        started = selectedRadius = false;
    }

    @Override public boolean selectPrimary(BlockVector3 point, SelectorLimits limits) {
        if (started && !selectedRadius && point.equals(region.getCenter().toBlockPoint())) return false;
        region.setCenter(point);
        region.setRadius(Vector3.ZERO);
        started = true;
        selectedRadius = false;
        return true;
    }

    @Override public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        if (!started) return false;
        region.extendRadius(point.toVector3().subtract(region.getCenter()).abs());
        selectedRadius = true;
        return true;
    }

    @Override public BlockVector3 getPrimaryPosition() throws IncompleteRegionException {
        return region.getCenter().toBlockPoint();
    }

    @Override public EllipsoidRegion getRegion() throws IncompleteRegionException {
        if (!isDefined()) throw new IncompleteRegionException();
        return region;
    }

    static Component centerLink(Vector3 point) {
        return TextComponent.of(point.toString())
            .clickEvent(ClickEvent.of(ClickEvent.Action.COPY_TO_CLIPBOARD, point.toParserString()))
            .hoverEvent(HoverEvent.of(HoverEvent.Action.SHOW_TEXT, TextComponent.of("Click to copy")));
    }

    @Override public List<Component> getSelectionInfoLines() {
        var lines = new ArrayList<Component>();
        var center = region.getCenter();
        var radius = region.getRadius();
        if (center.lengthSq() > 0) {
            lines.add(TranslatableComponent.of("worldedit.selection.ellipsoid.info.center", centerLink(center)));
        }
        if (radius.lengthSq() > 0) {
            lines.add(TranslatableComponent.of("worldedit.selection.ellipsoid.info.radius", TextComponent.of(radius.toString())));
        }
        return lines;
    }

    private void explain(Actor actor, LocalSession session, String key, Vector3 point) {
        var value = TextComponent.of(point.toString());
        actor.printInfo(isDefined() ? TranslatableComponent.of(key + "-area", value, TextComponent.of(region.getVolume()))
            : TranslatableComponent.of(key, value));
        session.describeCUI(actor);
    }

    @Override public void explainPrimarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        explain(actor, session, "worldedit.selection.ellipsoid.explain.primary", region.getCenter());
    }

    @Override public void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        explain(actor, session, "worldedit.selection.ellipsoid.explain.secondary", region.getRadius());
    }

    @Override public void explainRegionAdjust(Actor actor, LocalSession session) { session.describeCUI(actor); }
    @Override public String getLegacyTypeID() { return "cuboid"; }
    @Override public int getProtocolVersion() { return 1; }
    @Override public String getTypeID() { return "ellipsoid"; }

    @Override public void describeCUI(LocalSession session, Actor actor) {
        session.dispatchCUIEvent(actor, new SelectionEllipsoidPointEvent(0, region.getCenter().toBlockPoint()));
        session.dispatchCUIEvent(actor, new SelectionEllipsoidPointEvent(1, region.getRadius().toBlockPoint()));
    }

    @Override public void describeLegacyCUI(LocalSession session, Actor actor) {
        session.dispatchCUIEvent(actor, new SelectionPointEvent(0, region.getMinimumPoint(), getVolume()));
        session.dispatchCUIEvent(actor, new SelectionPointEvent(1, region.getMaximumPoint(), getVolume()));
    }
}
