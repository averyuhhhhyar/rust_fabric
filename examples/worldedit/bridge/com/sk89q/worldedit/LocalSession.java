// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.operation.Operations;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.session.ClipboardHolder;
import com.sk89q.worldedit.session.Placement;
import com.sk89q.worldedit.session.PlacementType;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.snapshot.Snapshot;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Objects;

/** The session owns the JVM selector, clipboard and original edit references for replay. */
public class LocalSession {
    public static int MAX_HISTORY_SIZE = 15;
    private final transient ArrayList<EditSession> history = new ArrayList<>();
    private transient int cursor;
    private transient RegionSelector selector = new CuboidRegionSelector();
    private transient Placement placement = new Placement(PlacementType.PLAYER, BlockVector3.ZERO);
    private transient World worldOverride;
    private transient ClipboardHolder clipboard;
    private transient int maxBlocksChanged = -1;
    private transient int maxTimeoutTime;
    private transient Snapshot snapshot;
    private transient SnapshotInfo experimental;
    private transient ZoneId timezone = ZoneId.systemDefault();
    private transient Mask mask;
    private transient boolean useInventory;
    private transient boolean tickingWatchdog = true;
    // Constructing a session for selection alone need not load the native effects adapter.
    private transient SideEffectSet effects;
    private transient boolean effectsAssigned;

    public Snapshot getSnapshot() { return snapshot; }
    public void setSnapshot(Snapshot snapshot) { this.snapshot = snapshot; }
    public SnapshotInfo getSnapshotExperimental() { return experimental; }
    public void setSnapshotExperimental(SnapshotInfo snapshot) { experimental = snapshot; }
    public ZoneId getTimeZone() { return timezone; }
    public void setTimezone(ZoneId timezone) { this.timezone = Objects.requireNonNull(timezone); }

    public Mask getMask() { return mask; }
    public void setMask(Mask mask) { this.mask = mask; }
    public boolean isUsingInventory() { return useInventory; }
    public void setUseInventory(boolean enabled) { useInventory = enabled; }
    public boolean isTickingWatchdog() { return tickingWatchdog; }
    public void setTickingWatchdog(boolean enabled) { tickingWatchdog = enabled; }

    public BlockBag getBlockBag(Player player) {
        Objects.requireNonNull(player);
        return useInventory ? player.getInventoryBlockBag() : null;
    }

    private SideEffectSet effects() {
        return effectsAssigned ? effects : SideEffectSet.defaults();
    }

    private void effects(SideEffectSet value) {
        effects = value;
        effectsAssigned = true;
    }

    public SideEffectSet getSideEffectSet() { return effects(); }
    public void setSideEffectSet(SideEffectSet value) { effects(value); }

    @Deprecated
    public boolean hasFastMode() { return !effects().doesApplyAny(); }

    @Deprecated
    public void setFastMode(boolean fast) { effects(fast ? SideEffectSet.none() : SideEffectSet.defaults()); }

    public ClipboardHolder getClipboard() throws EmptyClipboardException {
        if (clipboard == null) throw new EmptyClipboardException();
        return clipboard;
    }

    public void setClipboard(ClipboardHolder clipboard) { this.clipboard = clipboard; }

    public int getBlockChangeLimit() { return maxBlocksChanged; }
    public void setBlockChangeLimit(int limit) { maxBlocksChanged = limit; }
    public int getTimeout() { return maxTimeoutTime; }
    public void setTimeout(int timeout) { maxTimeoutTime = timeout; }

    public EditSession createEditSession(Actor actor) {
        Objects.requireNonNull(actor);
        World world = null;
        if (hasWorldOverride()) world = getWorldOverride();
        else if (actor instanceof Locatable location && location.getExtent() instanceof World current) world = current;

        var builder = WorldEdit.getInstance().newEditSessionBuilder()
            .world(world).actor(actor).maxBlocks(getBlockChangeLimit());
        if (actor.isPlayer() && actor instanceof Player player) builder.blockBag(getBlockBag(player));
        var session = builder.build();
        Request.applyIfPresent(request -> request.setEditSession(session));
        session.setMask(mask);
        prepare(session, actor);
        return session;
    }

    private void prepare(EditSession session, Actor actor) {
        session.setSideEffectApplier(effects());
        // The default FAST extent is already active. Reapplying it also commits plugin extents.
        if (session.isBufferingEnabled()) Operations.completeBlindly(session.commit());
        if (session.getSurvivalExtent() != null) {
            session.getSurvivalExtent().setStripNbt(!actor.hasPermission("worldedit.setnbt"));
        }
        session.setTickingWatchdog(tickingWatchdog);
    }

    public void clearHistory() {
        history.clear();
        cursor = 0;
    }

    public void remember(EditSession edit) {
        if (Objects.requireNonNull(edit).size() == 0) return;
        while (cursor < history.size()) history.removeLast();
        history.add(edit);
        while (history.size() > MAX_HISTORY_SIZE) history.removeFirst();
        cursor = history.size();
    }

    public EditSession undo(BlockBag bag, Actor actor) {
        Objects.requireNonNull(actor);
        if (cursor == 0) return null;
        // An undo claims its slot before invoking callbacks, a redo only after a successful close.
        var edit = history.get(--cursor);
        replay(edit, bag, actor, true);
        return edit;
    }

    public EditSession redo(BlockBag bag, Actor actor) {
        Objects.requireNonNull(actor);
        if (cursor >= history.size()) return null;
        var edit = history.get(cursor);
        replay(edit, bag, actor, false);
        cursor++;
        return edit;
    }

    private void replay(EditSession edit, BlockBag bag, Actor actor, boolean undo) {
        // History retains its original world. Actor selection, limits and masks apply only to new edits.
        try (var target = WorldEdit.getInstance().newEditSessionBuilder()
                .world(edit.getWorld()).blockBag(bag).actor(actor).build()) {
            prepare(target, actor);
            if (undo) edit.undo(target);
            else edit.redo(target);
        }
    }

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
