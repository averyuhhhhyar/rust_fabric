// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.cui.CUIRegion;
import com.sk89q.worldedit.internal.cui.SelectionMinMaxEvent;
import com.sk89q.worldedit.internal.cui.SelectionPoint2DEvent;
import com.sk89q.worldedit.internal.cui.SelectionShapeEvent;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Polygonal2DRegion;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import java.util.List;

/** The first click can have a different height from the finished polygon's floor. */
public class Polygonal2DRegionSelector implements RegionSelector, CUIRegion {
    private transient BlockVector3 primary;
    protected transient Polygonal2DRegion region;

    public Polygonal2DRegionSelector() { this((World) null); }
    public Polygonal2DRegionSelector(World world) { region = new Polygonal2DRegion(world); }

    public Polygonal2DRegionSelector(World world, List<BlockVector2> points, int minY, int maxY) {
        primary = points.get(0).toBlockVector3(minY);
        region = new Polygonal2DRegion(world, points, minY, maxY);
    }

    public Polygonal2DRegionSelector(RegionSelector previous) {
        this(previous.getIncompleteRegion().getWorld());
        if (previous instanceof Polygonal2DRegionSelector polygon) {
            primary = polygon.primary;
            region = new Polygonal2DRegion(polygon.region);
            return;
        }
        try {
            var shape = previous.getRegion();
            int floor = shape.getMinimumPoint().y();
            var points = shape.polygonize(Integer.MAX_VALUE);
            primary = points.get(0).toBlockVector3(floor);
            region = new Polygonal2DRegion(shape.getWorld(), points, floor, shape.getMaximumPoint().y());
        } catch (IncompleteRegionException incomplete) {
            // An incomplete non-polygon contributes only its world.
        }
    }

    @Override public World getWorld() { return region.getWorld(); }
    @Override public void setWorld(World world) { region.setWorld(world); }
    @Override public String getTypeName() { return "2Dx1D polygon"; }
    @Override public long getVolume() { return region.getVolume(); }
    @Override public boolean isDefined() { return region.size() > 2; }
    public int getPointCount() { return region.size(); }

    @Override public boolean selectPrimary(BlockVector3 point, SelectorLimits limits) {
        if (point.equals(primary)) return false;
        primary = point;
        region = new Polygonal2DRegion(region.getWorld());
        region.addPoint(point);
        region.expandY(point.y());
        return true;
    }

    @Override public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        var points = region.getPoints();
        if (!points.isEmpty()) {
            if (points.getLast().equals(point.toBlockVector2())) return false;
            var limit = limits.getPolygonVertexLimit();
            // The original check compares the existing count before insertion.
            if (limit.isPresent() && points.size() > limit.get()) return false;
        }
        region.addPoint(point);
        region.expandY(point.y());
        return true;
    }

    @Override public BlockVector3 getPrimaryPosition() throws IncompleteRegionException {
        if (primary == null) throw new IncompleteRegionException();
        return primary;
    }

    @Override public Polygonal2DRegion getRegion() throws IncompleteRegionException {
        if (!isDefined()) throw new IncompleteRegionException();
        return region;
    }

    @Override public Polygonal2DRegion getIncompleteRegion() { return region; }

    @Override public void learnChanges() {
        primary = region.getPoints().get(0).toBlockVector3(region.getMinimumPoint().y());
    }

    @Override public void clear() {
        primary = null;
        region = new Polygonal2DRegion(region.getWorld());
    }

    @Override public List<Component> getSelectionInfoLines() {
        return List.of(TranslatableComponent.of("worldedit.selection.polygon2d.info", TextComponent.of(region.size())));
    }

    @Override public int getProtocolVersion() { return 0; }
    @Override public String getTypeID() { return "polygon2d"; }
    @Override public String getLegacyTypeID() { return "polygon2d"; }

    @Override public void explainPrimarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        actor.printInfo(TranslatableComponent.of("worldedit.selection.polygon2d.explain.primary",
            TextComponent.of(point.toString())));
        session.dispatchCUIEvent(actor, new SelectionShapeEvent(getTypeID()));
        session.dispatchCUIEvent(actor, new SelectionPoint2DEvent(0, point, getVolume()));
        sendHeight(actor, session);
    }

    void explainPoint(Actor actor, BlockVector3 point) {
        actor.printInfo(TranslatableComponent.of("worldedit.selection.polygon2d.explain.secondary",
            TextComponent.of(region.size()), TextComponent.of(point.toString())));
    }

    @Override public void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        explainPoint(actor, point);
        session.dispatchCUIEvent(actor, new SelectionPoint2DEvent(region.size() - 1, point, getVolume()));
        sendHeight(actor, session);
    }

    @Override public void explainRegionAdjust(Actor actor, LocalSession session) {
        session.dispatchCUIEvent(actor, new SelectionShapeEvent(getTypeID()));
        describeCUI(session, actor);
    }

    private void sendHeight(Actor actor, LocalSession session) {
        session.dispatchCUIEvent(actor, new SelectionMinMaxEvent(region.getMinimumY(), region.getMaximumY()));
    }

    @Override public void describeCUI(LocalSession session, Actor actor) {
        var vertices = region.getPoints();
        for (int i = 0; i < vertices.size(); i++) {
            session.dispatchCUIEvent(actor, new SelectionPoint2DEvent(i, vertices.get(i), getVolume()));
        }
        sendHeight(actor, session);
    }

    @Override public void describeLegacyCUI(LocalSession session, Actor actor) { describeCUI(session, actor); }
}
