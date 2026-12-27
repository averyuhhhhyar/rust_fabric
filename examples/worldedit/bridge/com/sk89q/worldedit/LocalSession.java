// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.session.ClipboardHolder;
import com.sk89q.worldedit.session.Placement;
import com.sk89q.worldedit.session.PlacementType;
import com.sk89q.worldedit.world.World;
import java.util.Objects;

/** The session owns its selector and placement. A world change clears the selection. */
public class LocalSession {
    private transient RegionSelector selector = new CuboidRegionSelector();
    private transient Placement placement = new Placement(PlacementType.PLAYER, BlockVector3.ZERO);
    private transient World worldOverride;
    private transient ClipboardHolder clipboard;
    private transient int maxBlocksChanged = -1;
    private transient int maxTimeoutTime;

    public ClipboardHolder getClipboard() throws EmptyClipboardException {
        if (clipboard == null) throw new EmptyClipboardException();
        return clipboard;
    }

    public void setClipboard(ClipboardHolder clipboard) { this.clipboard = clipboard; }

    public int getBlockChangeLimit() { return maxBlocksChanged; }
    public void setBlockChangeLimit(int limit) { maxBlocksChanged = limit; }
    public int getTimeout() { return maxTimeoutTime; }
    public void setTimeout(int timeout) { maxTimeoutTime = timeout; }

    public boolean hasWorldOverride() {
        return worldOverride != null && worldOverride.isValid();
    }

    public World getWorldOverride() {
        return worldOverride != null && !worldOverride.isValid() ? null : worldOverride;
    }

    public void setWorldOverride(World worldOverride) {
        this.worldOverride = worldOverride;
    }

    private void checkOverride(World world) {
        if (hasWorldOverride() && !world.equals(getWorldOverride())) setWorldOverride(null);
    }

    public RegionSelector getRegionSelector(World world) {
        Objects.requireNonNull(world);
        if (selector.getWorld() == null || !selector.getWorld().equals(world)) {
            selector.setWorld(world);
            selector.clear();
            checkOverride(world);
        }
        return selector;
    }

    public void setRegionSelector(World world, RegionSelector selector) {
        Objects.requireNonNull(world);
        Objects.requireNonNull(selector).setWorld(world);
        this.selector = selector;
        checkOverride(world);
    }

    private boolean matches(World world) {
        return selector.getIncompleteRegion().getWorld() != null
            && selector.getIncompleteRegion().getWorld().equals(world);
    }

    public boolean isSelectionDefined(World world) {
        return matches(Objects.requireNonNull(world)) && selector.isDefined();
    }

    public World getSelectionWorld() {
        return selector.getIncompleteRegion().getWorld();
    }

    public Region getSelection() throws IncompleteRegionException {
        return getSelection(getSelectionWorld());
    }

    public Region getSelection(World world) throws IncompleteRegionException {
        if (world == null || !matches(world)) throw new IncompleteRegionException();
        return selector.getRegion();
    }

    public BlockVector3 getPlacementPosition(Actor actor) throws IncompleteRegionException {
        return placement.getPlacementPosition(selector, actor);
    }

    public Placement getPlacement() { return placement; }

    public void setPlacement(Placement placement) {
        if (placement.placementType() == PlacementType.HERE) {
            throw new IllegalStateException("PlacementType.HERE cannot be used. Use PLAYER or WORLD instead.");
        }
        this.placement = placement;
    }

    private void placeAt(boolean pos1) {
        placement = new Placement(pos1 ? PlacementType.POS1 : PlacementType.PLAYER, BlockVector3.ZERO);
    }

    @Deprecated
    public void setPlaceAtPos1(boolean placeAtPos1) { placeAt(placeAtPos1); }

    @Deprecated
    public boolean isPlaceAtPos1() { return placement.placementType() == PlacementType.POS1; }

    @Deprecated
    public boolean togglePlacementPosition() {
        placeAt(placement.placementType() != PlacementType.POS1);
        return placement.placementType() == PlacementType.POS1;
    }
}
