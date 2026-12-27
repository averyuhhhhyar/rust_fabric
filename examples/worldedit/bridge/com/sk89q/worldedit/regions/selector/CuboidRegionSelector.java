// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.internal.cui.CUIRegion;
import com.sk89q.worldedit.internal.cui.SelectionPointEvent;
import com.sk89q.worldedit.internal.cui.SelectionShapeEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.regions.Region;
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
import java.util.Objects;

/** Keep the clicked corners separate from the bounds until learnChanges(). */
public class CuboidRegionSelector implements RegionSelector, CUIRegion {
    protected transient BlockVector3 position1;
    protected transient BlockVector3 position2;
    protected transient CuboidRegion region;

    public CuboidRegionSelector() { this((World) null); }

    public CuboidRegionSelector(World world) {
        region = new CuboidRegion(world, BlockVector3.ZERO, BlockVector3.ZERO);
    }

    public CuboidRegionSelector(World world, BlockVector3 first, BlockVector3 second) {
        this(world);
        position1 = Objects.requireNonNull(first);
        position2 = Objects.requireNonNull(second);
        region.setPos1(first);
        region.setPos2(second);
    }

    public CuboidRegionSelector(RegionSelector previous) {
        this(previous.getIncompleteRegion().getWorld());
        if (previous instanceof CuboidRegionSelector cuboid) {
            position1 = cuboid.position1;
            position2 = cuboid.position2;
        } else {
            try {
                Region shape = previous.getRegion();
                position1 = shape.getMinimumPoint();
                position2 = shape.getMaximumPoint();
            } catch (IncompleteRegionException incomplete) {
                return;
            }
        }
        region.setPos1(position1);
        region.setPos2(position2);
    }

    public World getWorld() { return region.getWorld(); }
    public void setWorld(World world) { region.setWorld(world); }
    public String getTypeName() { return "cuboid"; }
    public boolean isDefined() { return position1 != null && position2 != null; }
    public long getVolume() { return isDefined() ? region.getVolume() : -1; }
    public CuboidRegion getIncompleteRegion() { return region; }

    public boolean selectPrimary(BlockVector3 point, SelectorLimits limits) {
        if (Objects.requireNonNull(point).equals(position1)) return false;
        position1 = point;
        region.setPos1(point);
        return true;
    }

    public boolean selectSecondary(BlockVector3 point, SelectorLimits limits) {
        if (Objects.requireNonNull(point).equals(position2)) return false;
        position2 = point;
        region.setPos2(point);
        return true;
    }

    public BlockVector3 getPrimaryPosition() throws IncompleteRegionException {
        if (position1 == null) throw new IncompleteRegionException();
        return position1;
    }

    public CuboidRegion getRegion() throws IncompleteRegionException {
        if (!isDefined()) throw new IncompleteRegionException();
        return region;
    }

    public void learnChanges() {
        position1 = region.getPos1();
        position2 = region.getPos2();
    }

    public void clear() {
        position1 = null;
        position2 = null;
        region.setPos1(BlockVector3.ZERO);
        region.setPos2(BlockVector3.ZERO);
    }

    @Override public void explainPrimarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        explain(actor, session, point, 0, position1, "worldedit.selection.cuboid.explain.primary");
    }

    @Override public void explainSecondarySelection(Actor actor, LocalSession session, BlockVector3 point) {
        explain(actor, session, point, 1, position2, "worldedit.selection.cuboid.explain.secondary");
    }

    private void explain(Actor actor, LocalSession session, BlockVector3 point,
            int side, BlockVector3 current, String key) {
        Objects.requireNonNull(actor);
        Objects.requireNonNull(session);
        Objects.requireNonNull(point);
        if (current != null) {
            var name = TextComponent.of(current.toString());
            actor.printInfo(isDefined()
                ? TranslatableComponent.of(key + "-area", name, TextComponent.of(region.getVolume()))
                : TranslatableComponent.of(key, name));
        }
        session.dispatchCUIEvent(actor, new SelectionPointEvent(side, point, getVolume()));
    }

    @Override public void explainRegionAdjust(Actor actor, LocalSession session) {
        session.dispatchCUIEvent(actor, new SelectionShapeEvent(getTypeID()));
        describeCUI(session, actor);
    }

    @Override public List<Component> getSelectionInfoLines() {
        var lines = new ArrayList<Component>(2);
        if (position1 != null) lines.add(info("worldedit.selection.cuboid.info.pos1", position1));
        if (position2 != null) lines.add(info("worldedit.selection.cuboid.info.pos2", position2));
        return lines;
    }

    private static Component info(String key, BlockVector3 point) {
        var label = TextComponent.of(point.toString())
            .clickEvent(ClickEvent.of(ClickEvent.Action.COPY_TO_CLIPBOARD, point.toParserString()))
            .hoverEvent(HoverEvent.of(HoverEvent.Action.SHOW_TEXT, TextComponent.of("Click to copy")));
        return TranslatableComponent.of(key, label);
    }

    @Override public void describeCUI(LocalSession session, Actor actor) {
        if (position1 != null) session.dispatchCUIEvent(actor, new SelectionPointEvent(0, position1, getVolume()));
        if (position2 != null) session.dispatchCUIEvent(actor, new SelectionPointEvent(1, position2, getVolume()));
    }

    @Override public void describeLegacyCUI(LocalSession session, Actor actor) { describeCUI(session, actor); }
    @Override public int getProtocolVersion() { return 0; }
    @Override public String getTypeID() { return "cuboid"; }
    @Override public String getLegacyTypeID() { return "cuboid"; }
}
