// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.cui.CUIRegion;
import com.sk89q.worldedit.internal.cui.SelectionPointEvent;
import com.sk89q.worldedit.internal.cui.SelectionPolygonEvent;
import com.sk89q.worldedit.internal.cui.SelectionShapeEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.ConvexPolyhedralRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.limit.SelectorLimits;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Objects;

public class ConvexPolyhedralRegionSelector implements RegionSelector, CUIRegion {
    private final transient ConvexPolyhedralRegion region;
    private transient BlockVector3 first;

    public ConvexPolyhedralRegionSelector() { this((World) null); }
    public ConvexPolyhedralRegionSelector(World world) { region = new ConvexPolyhedralRegion(world); }

    @SuppressWarnings("this-escape")
    public ConvexPolyhedralRegionSelector(RegionSelector previous) {
        if (previous instanceof ConvexPolyhedralRegionSelector hull) {
            first = hull.first;
            region = new ConvexPolyhedralRegion(hull.region);
            return;
        }
        Region source;
        try {
            source = previous.getRegion();
        } catch (IncompleteRegionException incomplete) {
            region = new ConvexPolyhedralRegion(previous.getIncompleteRegion().getWorld());
            return;
        }
        int low = source.getMinimumPoint().y();
        int high = source.getMaximumPoint().y();
        region = new ConvexPolyhedralRegion(source.getWorld());
        for (var point : new ArrayList<>(source.polygonize(Integer.MAX_VALUE))) {
            region.addVertex(point.toBlockVector3(low));
            region.addVertex(point.toBlockVector3(high));
        }
        learnChanges();
    }

    @Override public World getWorld() { return region.getWorld(); }
    @Override public void setWorld(World world) { region.setWorld(world); }
    @Override public boolean isDefined() { return region.isDefined(); }
    @Override public long getVolume() { return region.getVolume(); }
    @Override public String getTypeName() { return "Convex Polyhedron"; }
    @Override public Region getIncompleteRegion() { return region; }
    @Override public BlockVector3 getPrimaryPosition() throws IncompleteRegionException { return first; }
    @Override public void learnChanges() { first = region.getVertices().iterator().next(); }
    @Override public void clear() { region.clear(); }

    @Override public Region getRegion() throws IncompleteRegionException {
        if (!region.isDefined()) throw new IncompleteRegionException();
        return region;
    }

    @Override public boolean selectPrimary(BlockVector3 point, SelectorLimits limits) {
        Objects.requireNonNull(point);
        clear();
        first = point;
        return region.addVertex(point);
    }

    @Override public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        Objects.requireNonNull(point);
        var limit = limits.getPolyhedronVertexLimit();
        if (limit.isPresent() && region.getVertices().size() > limit.get()) return false;
        return region.addVertex(point);
    }

    @Override public List<Component> getSelectionInfoLines() {
        var lines = new ArrayList<Component>();
        lines.add(TranslatableComponent.of("worldedit.selection.convex.info.vertices",
            TextComponent.of(region.getVertices().size())));
        lines.add(TranslatableComponent.of("worldedit.selection.convex.info.triangles",
            TextComponent.of(region.getTriangles().size())));
        return lines;
    }

    @Override public void explainPrimarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        Objects.requireNonNull(point);
        Objects.requireNonNull(actor);
        session.dispatchCUIEvent(actor, new SelectionShapeEvent(getTypeID()));
        session.describeCUI(actor);
        actor.printInfo(TranslatableComponent.of("worldedit.selection.convex.explain.primary",
            TextComponent.of(point.toString())));
    }

    @Override public void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        Objects.requireNonNull(point);
        Objects.requireNonNull(actor);
        session.describeCUI(actor);
        actor.printInfo(TranslatableComponent.of("worldedit.selection.convex.explain.secondary",
            TextComponent.of(point.toString())));
    }

    @Override public void explainRegionAdjust(Actor actor, LocalSession session) {
        Objects.requireNonNull(actor);
        session.dispatchCUIEvent(actor, new SelectionShapeEvent(getTypeID()));
        session.describeCUI(actor);
    }

    @Override public int getProtocolVersion() { return 3; }
    @Override public String getTypeID() { return "polyhedron"; }
    @Override public String getLegacyTypeID() { return "cuboid"; }

    @Override public void describeCUI(LocalSession session, Actor actor) {
        Objects.requireNonNull(actor);
        Objects.requireNonNull(session);
        var vertices = region.getVertices();
        var triangles = region.getTriangles();
        var ids = new HashMap<BlockVector3, Integer>(vertices.size());
        int index = 0;
        for (var vertex : vertices) {
            ids.put(vertex, index);
            session.dispatchCUIEvent(actor, new SelectionPointEvent(index++, vertex, getVolume()));
        }
        for (var face : triangles) {
            int[] polygon = new int[3];
            for (int i = 0; i < 3; i++) polygon[i] = ids.get(face.getVertex(i).toBlockPoint());
            session.dispatchCUIEvent(actor, new SelectionPolygonEvent(polygon));
        }
    }

    @Override public void describeLegacyCUI(LocalSession session, Actor actor) {
        Objects.requireNonNull(actor);
        Objects.requireNonNull(session);
        if (!isDefined()) return;
        session.dispatchCUIEvent(actor, new SelectionPointEvent(0, region.getMinimumPoint(), getVolume()));
        session.dispatchCUIEvent(actor, new SelectionPointEvent(1, region.getMaximumPoint(), getVolume()));
    }
}
