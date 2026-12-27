// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.command.tool.BlockTool;
import com.sk89q.worldedit.command.tool.BrushTool;
import com.sk89q.worldedit.command.tool.InvalidToolBindException;
import com.sk89q.worldedit.command.tool.NavigationWand;
import com.sk89q.worldedit.command.tool.SelectionWand;
import com.sk89q.worldedit.command.tool.SinglePickaxe;
import com.sk89q.worldedit.command.tool.Tool;
import com.sk89q.worldedit.command.tool.brush.Brush;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.internal.cui.CUIRegion;
import com.sk89q.worldedit.internal.cui.SelectionShapeEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import com.sk89q.worldedit.session.ClipboardHolder;
import com.sk89q.worldedit.session.Placement;
import com.sk89q.worldedit.session.PlacementType;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.Countable;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.snapshot.Snapshot;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import dev.rustfabric.worldedit.LiveEdits;
import dev.rustfabric.worldedit.SelectionOverlay;
import dev.rustfabric.worldedit.SnapshotTime;
import dev.rustfabric.worldedit.ToolInput;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.atomic.AtomicBoolean;

/** The session owns the JVM selector, clipboard and original edit references for replay. */
public class LocalSession {
    public static int MAX_HISTORY_SIZE = 15;
    private final transient ArrayList<EditSession> history = new ArrayList<>();
    private final transient HashMap<ItemType, Tool> tools = new HashMap<>();
    private final transient AtomicBoolean dirty = new AtomicBoolean();
    private transient LocalConfiguration config;
    private transient boolean pickaxeEnabled;
    private transient BlockTool superPickaxe = new SinglePickaxe();
    private transient boolean cuiSupport;
    private transient int cuiVersion = -1;
    private transient int failedCuiAttempts;
    private transient SelectionOverlay overlay;
    // JsonFileSessionStore persists just these properties. Keep member names
    // compatible with existing UUID session files, including nullable flags.
    private String lastScript;
    private RegionSelectorType defaultSelector;
    private boolean useServerCUI;
    private String wandItem;
    private Boolean wandItemDefault;
    private String navWandItem;
    private Boolean navWandItemDefault;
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
    private transient boolean tracing;
    private transient boolean announced;
    private transient List<Countable<BlockState>> lastDistribution;
    // Constructing a session for selection alone need not load the native effects adapter.
    @SuppressWarnings("deprecation")
    private transient EditSession.ReorderMode reorderMode = EditSession.ReorderMode.FAST;
    private transient SideEffectSet effects;
    private transient boolean effectsAssigned;

    public Snapshot getSnapshot() { return snapshot; }
    public void setSnapshot(Snapshot snapshot) { this.snapshot = snapshot; }
    public SnapshotInfo getSnapshotExperimental() { return experimental; }
    public void setSnapshotExperimental(SnapshotInfo snapshot) { experimental = snapshot; }
    public ZoneId getTimeZone() { return timezone; }
    public void setTimezone(ZoneId timezone) { this.timezone = Objects.requireNonNull(timezone); }

    /** Guess the start of the requested span in this session's time zone. */
    public Calendar detectDate(String input) {
        return SnapshotTime.detect(getTimeZone(), Objects.requireNonNull(input));
    }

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

    @Deprecated public EditSession.ReorderMode getReorderMode() { return reorderMode; }
    @Deprecated public void setReorderMode(EditSession.ReorderMode mode) { reorderMode = mode; }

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
            .world(world).actor(actor).maxBlocks(getBlockChangeLimit()).tracing(isTracingActions());
        if (actor.isPlayer() && actor instanceof Player player) builder.blockBag(getBlockBag(player));
        var session = builder.build();
        Request.applyIfPresent(request -> request.setEditSession(session));
        session.setMask(this instanceof LiveEdits.Owner ? getMask() : mask);
        prepare(session, actor);
        return session;
    }

    @SuppressWarnings("deprecation")
    private void prepare(EditSession session, Actor actor) {
        session.setSideEffectApplier(this instanceof LiveEdits.Owner ? getSideEffectSet() : effects());
        session.setReorderMode(this instanceof LiveEdits.Owner ? getReorderMode() : reorderMode);
        if (session.getSurvivalExtent() != null) {
            session.getSurvivalExtent().setStripNbt(!actor.hasPermission("worldedit.setnbt"));
        }
        session.setTickingWatchdog(isTickingWatchdog());
    }

    private LiveEdits liveEdits() {
        return this instanceof LiveEdits.Owner owner ? owner.edits() : null;
    }

    public void clearHistory() {
        var live = liveEdits();
        if (live != null) live.clear(false);
        history.clear();
        cursor = 0;
    }

    public void remember(EditSession edit) {
        if (Objects.requireNonNull(edit).size() == 0) return;
        var live = liveEdits();
        if (live != null) {
            live.remember(edit, this::replay);
            return;
        }
        while (cursor < history.size()) history.removeLast();
        history.add(edit);
        while (history.size() > MAX_HISTORY_SIZE) history.removeFirst();
        cursor = history.size();
    }

    private static EditSession archived(World world) {
        // This stores past changes. Only the actual replay target is a new
        // operation and posts construction events to registered listeners.
        return new EditSession(new EventBus(), world, -1, null, null, false,
                new dev.rustfabric.worldedit.ArchivedHistory());
    }

    public EditSession undo(BlockBag bag, Actor actor) {
        Objects.requireNonNull(actor);
        var live = liveEdits();
        if (live != null) return live.step(bag, actor, false, this::replay, LocalSession::archived);
        if (cursor == 0) return null;
        // An undo claims its slot before invoking callbacks, a redo only after a successful close.
        var edit = history.get(--cursor);
        replay(edit, bag, actor, true);
        return edit;
    }

    public EditSession redo(BlockBag bag, Actor actor) {
        Objects.requireNonNull(actor);
        var live = liveEdits();
        if (live != null) return live.step(bag, actor, true, this::replay, LocalSession::archived);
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

    public RegionSelectorType getDefaultRegionSelector() { return defaultSelector; }

    public void setDefaultRegionSelector(RegionSelectorType type) {
        defaultSelector = Objects.requireNonNull(type);
        dirty.set(true);
    }

    public void postLoad() {
        if (defaultSelector != null) selector = defaultSelector.createSelector();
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

    public LocalSession() {}
    public LocalSession(LocalConfiguration config) { this.config = config; }
    public void setConfiguration(LocalConfiguration config) { this.config = Objects.requireNonNull(config); }

    public boolean isDirty() { return dirty.get(); }
    public boolean compareAndResetDirty() { return dirty.getAndSet(false); }
    public boolean hasSuperPickAxe() { return pickaxeEnabled; }
    public void enableSuperPickAxe() { pickaxe(true); }
    public void disableSuperPickAxe() { pickaxe(false); }
    public boolean toggleSuperPickAxe() { return pickaxe(!hasSuperPickAxe()); }

    private boolean pickaxe(boolean enabled) {
        if (this instanceof ToolInput.Owner owner) owner.enablePickaxe(enabled);
        pickaxeEnabled = enabled;
        return enabled;
    }

    public BlockTool getSuperPickaxe() {
        if (this instanceof ToolInput.Owner owner) superPickaxe = owner.resolvePickaxe(superPickaxe);
        return superPickaxe;
    }

    public void setSuperPickaxe(BlockTool tool) {
        Objects.requireNonNull(tool);
        if (this instanceof ToolInput.Owner owner) owner.publishPickaxe(tool);
        superPickaxe = tool;
    }

    @Deprecated public boolean isToolControlEnabled() { return true; }
    @Deprecated public void setToolControl(boolean enabled) { /* Each tool has its own binding. */ }

    public Tool getTool(ItemType item) {
        var tool = tools.get(item);
        if (!(this instanceof ToolInput.Owner owner)) return tool;
        // A command can replace or unbind a JVM tool. Release that reference
        // on observation and keep a stable identity for built-in replacements.
        var active = owner.resolve(item, tool);
        if (active != tool) {
            if (active == null) tools.remove(item);
            else tools.put(item, active);
        }
        return active;
    }
    public String getWandItem() { return wandItem; }
    public String getNavWandItem() { return navWandItem; }

    public boolean isWandItemDefault() {
        if (wandItemDefault == null) {
            wandItemDefault = Objects.equals(wandItem, config.wandItem);
            dirty.set(true);
        }
        return wandItemDefault;
    }

    public boolean isNavWandItemDefault() {
        if (navWandItemDefault == null) {
            navWandItemDefault = Objects.equals(navWandItem, config.navigationWand);
            dirty.set(true);
        }
        return navWandItemDefault;
    }

    public BrushTool getBrush(ItemType item) {
        return getTool(item) instanceof BrushTool brush ? brush : null;
    }

    @Deprecated
    public BrushTool getBrushTool(ItemType item) throws InvalidToolBindException {
        var existing = getBrush(item);
        if (existing != null) return existing;
        var tool = new BrushTool("worldedit.brush.sphere");
        setTool(item, tool);
        return tool;
    }

    public BrushTool forceBrush(ItemType item, Brush brush, String permission) throws InvalidToolBindException {
        var existing = getBrush(item);
        if (existing == null) {
            var tool = new BrushTool(brush, permission);
            setTool(item, tool);
            return tool;
        }
        existing.setBrush(brush, permission);
        return existing;
    }

    public void setTool(ItemType item, Tool tool) throws InvalidToolBindException {
        if (item.hasBlockType()) {
            throw new InvalidToolBindException(item, TranslatableComponent.of("worldedit.tool.error.item-only"));
        }
        if (this instanceof ToolInput.Owner owner) owner.publish(item, tool);
        if (tool instanceof SelectionWand) {
            if (wandItem != null) tools.remove(ItemType.REGISTRY.get(wandItem));
            wandItem = item.id();
            wandItemDefault = wandItem.equals(config.wandItem);
            dirty.set(true);
        } else if (tool instanceof NavigationWand) {
            if (navWandItem != null) tools.remove(ItemType.REGISTRY.get(navWandItem));
            navWandItem = item.id();
            navWandItemDefault = navWandItem.equals(config.navigationWand);
            dirty.set(true);
        } else if (tool == null) {
            if (item.id().equals(wandItem)) {
                wandItem = null;
                dirty.set(true);
            } else if (item.id().equals(navWandItem)) {
                navWandItem = null;
                dirty.set(true);
            }
        }
        if (tool == null) tools.remove(item);
        else tools.put(item, tool);
    }

    public List<Countable<BlockState>> getLastDistribution() {
        return lastDistribution == null ? null : Collections.unmodifiableList(lastDistribution);
    }

    public void setLastDistribution(List<Countable<BlockState>> distribution) {
        lastDistribution = distribution;
    }

    public String getLastScript() { return lastScript; }

    public void setLastScript(String lastScript) {
        this.lastScript = lastScript;
        dirty.set(true);
    }

    public boolean isTracingActions() { return tracing; }
    public void setTracingActions(boolean enabled) { tracing = enabled; }

    public void tellVersion(Actor actor) {
        if (announced) return;
        announced = true;
        actor.sendAnnouncements();
    }

    public boolean shouldUseServerCUI() { return useServerCUI; }

    public void setUseServerCUI(boolean enabled) {
        useServerCUI = enabled;
        dirty.set(true);
    }

    public void onIdle() {
        overlay = null;
        cuiVersion = -1;
        cuiSupport = false;
        failedCuiAttempts = 0;
    }

    public boolean hasCUISupport() { return cuiSupport; }
    public void setCUISupport(boolean support) { cuiSupport = support; }
    public int getCUIVersion() { return cuiVersion; }
    public void setCUIVersion(int version) {
        if (version < 0) throw new IllegalArgumentException(
            "CUI protocol version must be non-negative, but '" + version + "' was received.");
        cuiVersion = version;
    }

    /** Caller-side initialization does not authorize a PLAY channel. */
    public void handleCUIInitializationMessage(String type, List<String> arguments, Actor actor) {
        Objects.requireNonNull(type);
        Objects.requireNonNull(arguments);
        if (hasCUISupport()) {
            dispatchCUISelection(actor);
            return;
        }
        if (failedCuiAttempts >= 4 || arguments.isEmpty() || !type.equalsIgnoreCase("v")) return;
        if (arguments.size() != 1) {
            failedCuiAttempts++;
            return;
        }
        int version;
        try {
            version = Integer.parseInt(arguments.getFirst());
        } catch (NumberFormatException malformed) {
            failedCuiAttempts++;
            System.getLogger(LocalSession.class.getName()).log(System.Logger.Level.WARNING,
                "Error while reading CUI init message");
            return;
        }
        // These public setters are observable even if version validation throws.
        setCUISupport(true);
        setCUIVersion(version);
        dispatchCUISelection(actor);
    }

    /** @deprecated Use the event type and arguments overload. */
    @Deprecated
    public void handleCUIInitializationMessage(String text, Actor actor) {
        var fields = Objects.requireNonNull(text).split("\\|");
        handleCUIInitializationMessage(fields[0], java.util.Arrays.asList(fields).subList(1, fields.length), actor);
    }

    public void updateServerCUI(Actor actor) {
        if (!actor.isPlayer() || !config.serverSideCUI) return;
        if (overlay == null) overlay = new SelectionOverlay();
        overlay.display((Player) actor, useServerCUI && !hasCUISupport());
    }

    public void dispatchCUIEvent(Actor actor, CUIEvent event) {
        Objects.requireNonNull(actor);
        Objects.requireNonNull(event);
        if (hasCUISupport()) actor.dispatchCUIEvent(event);
        else if (useServerCUI) updateServerCUI(actor);
    }

    public void dispatchCUISetup(Actor actor) { dispatchCUISelection(actor); }
    public void dispatchCUISelection(Actor actor) { describe(actor, true); }
    public void describeCUI(Actor actor) { describe(actor, false); }

    private void describe(Actor actor, boolean announce) {
        Objects.requireNonNull(actor);
        if (!hasCUISupport()) {
            if (announce && useServerCUI) updateServerCUI(actor);
            return;
        }
        if (!(selector instanceof CUIRegion region)) return;
        boolean legacy = region.getProtocolVersion() > cuiVersion;
        if (announce) {
            actor.dispatchCUIEvent(new SelectionShapeEvent(legacy ? region.getLegacyTypeID() : region.getTypeID()));
        }
        if (legacy) region.describeLegacyCUI(this, actor);
        else region.describeCUI(this, actor);
    }
}
