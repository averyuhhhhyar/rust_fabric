// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.EmptyClipboardException;
import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.command.tool.AreaPickaxe;
import com.sk89q.worldedit.command.tool.BlockDataCyler;
import com.sk89q.worldedit.command.tool.BlockTool;
import com.sk89q.worldedit.command.tool.FloatingTreeRemover;
import com.sk89q.worldedit.command.tool.InvalidToolBindException;
import com.sk89q.worldedit.command.tool.NavigationWand;
import com.sk89q.worldedit.command.tool.QueryTool;
import com.sk89q.worldedit.command.tool.RecursivePickaxe;
import com.sk89q.worldedit.command.tool.SelectionWand;
import com.sk89q.worldedit.command.tool.SinglePickaxe;
import com.sk89q.worldedit.command.tool.Tool;
import com.sk89q.worldedit.command.tool.TreePlanter;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.mask.Masks;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.generation.TreeType;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.snapshot.experimental.SnapshotInfo;
import dev.rustfabric.worldedit.CuiEvents;
import dev.rustfabric.worldedit.ClipboardLink;
import dev.rustfabric.worldedit.LiveEdits;
import dev.rustfabric.worldedit.LiveMask;
import dev.rustfabric.worldedit.PlayerSelection;
import dev.rustfabric.worldedit.SessionMasks;
import dev.rustfabric.worldedit.SessionPickaxe;
import dev.rustfabric.worldedit.SessionPolicy;
import dev.rustfabric.worldedit.SessionSnapshots;
import dev.rustfabric.worldedit.SessionZone;
import dev.rustfabric.worldedit.SnapshotFiles;
import dev.rustfabric.worldedit.ToolBindings;
import dev.rustfabric.worldedit.ToolInput;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.lang.ref.WeakReference;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.time.ZoneId;
import java.util.Arrays;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicLong;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;

/** A live player's JVM selection view. Command state stays on the owner thread. */
final class CommandSession extends LocalSession implements ToolInput.Owner, LiveMask.Owner,
        FabricWorldEdit.Profile, ClipboardLink.Owner {
    private static final AtomicLong NEXT = new AtomicLong();
    private final String uid;
    private volatile long bindingId;
    private boolean customBindings;
    private volatile LiveEdits history;
    private final WeakReference<MinecraftServer> server;
    private final long owner = Thread.currentThread().threadId();
    private final UUID id;
    private final byte[] identity;
    private final ClipboardLink copies;
    private int[] corners = new int[SelectionFrame.HEADER];
    private int[] last = new int[SelectionFrame.HEADER];
    private byte[] key = new byte[64];
    private byte[] assigned;
    private boolean refreshing;
    private long observedPreference;

    CommandSession(MinecraftServer server, UUID id) {
        this.server = new WeakReference<>(server);
        this.id = id;
        uid = id.toString();
        identity = uid.getBytes(StandardCharsets.UTF_8);
        copies = new ClipboardLink(identity);
    }

    // Native defaults already exist. Publish only saved overrides after
    // winning the insertion race and before the first player command.
    void attach() {
        bindingId = NEXT.incrementAndGet();
        history = new LiveEdits(this, uid, bindingId);
        if (super.shouldUseServerCUI()) writeProfile(RESTORE | DRAW_ON, EMPTY);
        String script = super.getLastScript();
        if (script != null && StandardCharsets.UTF_8.newEncoder().canEncode(script)) {
            writeProfile(RESTORE | SCRIPT, script.getBytes(StandardCharsets.UTF_8));
        }
        RegionSelectorType saved = super.getDefaultRegionSelector();
        if (saved != null) {
            int code = saved.ordinal() + 1;
            // Bit 8 restores only a fresh actor. A later command result wins.
            long stamp = PlayerSelection.preference(identity, 0x100 | code);
            if (stamp > 0 && (stamp & 255) == code) observedPreference = stamp;
        }
        String selection = getWandItem();
        String navigation = getNavWandItem();
        boolean select = selection != null && !isWandItemDefault();
        boolean navigate = navigation != null && !isNavWandItemDefault();
        // The pickaxe can already exist before the ordinary tools are initialized.
        if ((!select && !navigate) || ToolBindings.lookup(uid, select ? selection : navigation, bindingId) >= 0) {
            return;
        }
        var live = liveServer();
        var player = live == null ? null : live.getPlayerList().getPlayer(id);
        if (player == null || player.hasDisconnected()) return;
        if (select) ToolBindings.bind(player, selection, 1, bindingId);
        if (navigate) ToolBindings.bind(player, navigation, 2, bindingId);
    }

    // SessionPolicy.profile uses bit 8 during initial restoration and bit 9
    // to confirm a completed command still owns the value after callbacks.
    private static final int RESTORE = 0x100, VERIFY = 0x200;
    private static final int DRAW_ON = 1, DRAW_OFF = 2, SCRIPT = 3, CLEAR_SCRIPT = 4;
    private static final byte[] EMPTY = new byte[0];

    private void writeProfile(int action, byte[] value) {
        if (!SessionPolicy.profile(identity, action, value)) {
            throw new IllegalStateException("Cannot change session settings during a mutation");
        }
    }

    @Override public boolean isTickingWatchdog() {
        if (bindingId == 0 || liveServer() == null) return super.isTickingWatchdog();
        return SessionPolicy.watchdog(identity, -1) == 1;
    }

    @Override public void setTickingWatchdog(boolean enabled) {
        if (bindingId != 0 && liveServer() != null && SessionPolicy.watchdog(identity, enabled ? 1 : 0) < 0) {
            throw new IllegalStateException("Cannot change watchdog mode during an operation");
        }
        super.setTickingWatchdog(enabled);
    }

    @Override public boolean isTracingActions() {
        if (bindingId == 0 || liveServer() == null) return super.isTracingActions();
        return SessionPolicy.tracing(identity, -1) == 1;
    }

    @Override public void setTracingActions(boolean enabled) {
        if (bindingId != 0 && liveServer() != null && SessionPolicy.tracing(identity, enabled ? 1 : 0) < 0) {
            throw new IllegalStateException("Cannot change tracing during an operation");
        }
        super.setTracingActions(enabled);
    }

    @Override public void setUseServerCUI(boolean enabled) {
        if (bindingId != 0 && liveServer() != null) writeProfile(enabled ? DRAW_ON : DRAW_OFF, EMPTY);
        super.setUseServerCUI(enabled);
    }

    @Override public void setLastScript(String name) {
        if (bindingId != 0 && liveServer() != null) {
            if (name != null && !StandardCharsets.UTF_8.newEncoder().canEncode(name)) {
                throw new IllegalArgumentException("Invalid script name encoding");
            }
            if (name == null) writeProfile(CLEAR_SCRIPT, EMPTY);
            else writeProfile(SCRIPT, name.getBytes(StandardCharsets.UTF_8));
        }
        super.setLastScript(name);
    }

    @Override public void rememberDraw(boolean enabled) {
        int action = VERIFY | (enabled ? DRAW_ON : DRAW_OFF);
        if (bindingId != 0 && liveServer() != null && SessionPolicy.profile(identity, action, EMPTY)) {
            super.setUseServerCUI(enabled);
        }
    }

    @Override public void rememberScript(String name) {
        if (bindingId != 0 && liveServer() != null
                && SessionPolicy.profile(identity, VERIFY | SCRIPT, name.getBytes(StandardCharsets.UTF_8))) {
            super.setLastScript(name);
        }
    }

    @Override public LiveEdits edits() {
        return liveServer() == null ? null : history;
    }

    @Override public ServerPlayer historyPlayer() {
        var live = liveServer();
        var player = live == null ? null : live.getPlayerList().getPlayer(id);
        if (player == null || player.hasDisconnected()) throw new IllegalStateException("No live player for history");
        return player;
    }

    void detach() {
        var edits = history;
        history = null;
        if (edits != null && Thread.currentThread().threadId() == owner) edits.clear(true);
        copies.retire();
        long previous = bindingId;
        if (previous != 0 && Thread.currentThread().threadId() == owner) {
            SessionPolicy.reorder(identity, -1);
        }
        bindingId = 0;
        trees = null;
        server.clear();
        if (customBindings && previous != 0 && Thread.currentThread().threadId() == owner) {
            ToolBindings.detach(uid, previous);
        }
    }

    private MinecraftServer liveServer() {
        var live = server.get();
        if (live != null && (Thread.currentThread().threadId() != owner || !live.isSameThread())) {
            throw new IllegalStateException("A live session requires its server thread");
        }
        return live;
    }

    @Override public long bindingId() { return bindingId; }

    private void bind(String item, int operation) {
        var live = liveServer();
        long current = bindingId;
        if (live == null || current == 0) return;
        var player = live.getPlayerList().getPlayer(id);
        if (operation == 3 || operation == 6) customBindings = true;
        if (player == null || player.hasDisconnected() || !ToolBindings.bind(player, item, operation, current)) {
            throw new IllegalStateException("The command tool binding is unavailable");
        }
    }

    // An assignment made by a command has already updated the held-item
    // filter. Run the ordinary saved-field and tool-map logic exactly once.
    private record Published(ItemType item, Tool tool) {}
    private Published published;

    @Override public void rememberWand(String key, int action) {
        if (liveServer() == null || bindingId == 0 || action < 0 || action > 2) return;
        var item = ItemType.REGISTRY.get(key);
        if (item == null || ToolBindings.lookup(uid, key, bindingId) != action) return;
        Tool next = action == 0 ? null : action == 1 ? new SelectionWand() : new NavigationWand();
        Published previous = published;
        published = new Published(item, next);
        try {
            super.setTool(item, next);
        } catch (InvalidToolBindException invalid) {
            throw new IllegalStateException("Cannot record a wand on a block item", invalid);
        } finally {
            published = previous;
        }
    }

    @Override public void publish(ItemType item, Tool tool) {
        if (published != null && published.item() == item && published.tool() == tool) return;
        // Only the exact built-in classes use the native fast path. An
        // overridden action must run on the caller's original Java object.
        int action = tool == null ? 0 : tool.getClass() == SelectionWand.class ? 1
            : tool.getClass() == NavigationWand.class ? 2 : 3;
        bind(item.id(), action);
        if (trees != null) trees.remove(item);
    }

    // A toggle changes held items only. An explicit assignment also changes
    // the selected tool, including when the player has it switched off.
    @Override public void enablePickaxe(boolean enabled) {
        bind("", enabled ? 8 : 4);
    }

    private final double[] pickaxeRange = new double[1];
    private long observedPickaxe = -1;

    @Override public void publishPickaxe(BlockTool tool) {
        boolean single = tool.getClass() == SinglePickaxe.class;
        bind("", single ? 5 : 6);
        observedPickaxe = single && bindingId != 0 ? SessionPickaxe.current(identity, pickaxeRange) : -1;
    }

    @Override public BlockTool resolvePickaxe(BlockTool current) {
        if (bindingId == 0 || liveServer() == null) return current;
        long stamp = SessionPickaxe.current(identity, pickaxeRange);
        if (stamp < 0 || stamp == observedPickaxe) return current;
        BlockTool active = switch ((int) (stamp & 255)) {
            case 1 -> new SinglePickaxe();
            case 2 -> new AreaPickaxe((int) pickaxeRange[0]);
            case 3 -> new RecursivePickaxe(pickaxeRange[0]);
            default -> throw new IllegalStateException("Unknown pickaxe mode");
        };
        observedPickaxe = stamp;
        return active;
    }

    // Only observed native tree bindings need a key. LocalSession already
    // owns the corresponding tool and releases it on replacement.
    private HashMap<ItemType, TreeType> trees;

    @Override public Tool resolve(ItemType item, Tool tool) {
        if (item == null || bindingId == 0 || liveServer() == null) return tool;
        int action = ToolBindings.lookup(uid, item.id(), bindingId);
        if (action == 7) {
            var key = ToolBindings.tree(uid, item.id());
            var type = key.isEmpty() ? null : TreeType.REGISTRY.get(key);
            if (type == null) return null;
            if (trees == null) trees = new HashMap<>();
            if (trees.put(item, type) == type && tool != null && tool.getClass() == TreePlanter.class) return tool;
            return new TreePlanter(type);
        }
        if (action >= 0 && trees != null) trees.remove(item);
        return switch (action) {
            case 0 -> null;
            case 1 -> tool != null && tool.getClass() == SelectionWand.class ? tool : new SelectionWand();
            case 2 -> tool != null && tool.getClass() == NavigationWand.class ? tool : new NavigationWand();
            case 9 -> tool != null && tool.getClass() == FloatingTreeRemover.class ? tool : new FloatingTreeRemover();
            case 10 -> tool != null && tool.getClass() == QueryTool.class ? tool : new QueryTool();
            case 11 -> BlockDataCyler.Binding.resolve(uid, item.id(), tool);
            default -> tool;
        };
    }

    // Keep the immutable API object when the native state is unchanged.
    // A command crossing dimensions can replace the bitmap between edits.
    private int effectBits = -1;

    private static final class Effects {
        private static final SideEffect[] KEYS = SideEffect.values();
        private static final SideEffect.State[] STATES = SideEffect.State.values();
        private static final int DEFAULT = encode(SideEffectSet.defaults());
        private static final int NONE = encode(SideEffectSet.none());

        static int encode(SideEffectSet set) {
            int bits = 0;
            for (var key : KEYS) bits |= set.getState(key).ordinal() << (2 * key.ordinal());
            return bits;
        }

        static SideEffectSet decode(int bits, boolean derived) {
            if (!derived && bits == DEFAULT) return SideEffectSet.defaults();
            if (!derived && bits == NONE) return SideEffectSet.none();
            var values = new EnumMap<SideEffect, SideEffect.State>(SideEffect.class);
            for (var key : KEYS) values.put(key, STATES[(bits >>> (2 * key.ordinal())) & 3]);
            return new SideEffectSet(values);
        }
    }

    @Override public SideEffectSet getSideEffectSet() {
        if (bindingId != 0 && liveServer() != null) {
            int bits = SessionPolicy.effects(identity, -1);
            if (bits < 0) throw new IllegalStateException("Invalid command side effects");
            if (bits != effectBits) {
                // The upper word announces a command replacement. Only a
                // derived set needs a new object even if it equals a preset.
                int state = bits & 0xffff;
                super.setSideEffectSet(Effects.decode(state, (bits >>> 16) == 2));
                effectBits = state;
            }
        }
        return super.getSideEffectSet();
    }

    @Override public void setSideEffectSet(SideEffectSet set) {
        if (bindingId != 0 && liveServer() != null) {
            int bits = Effects.encode(set);
            if (SessionPolicy.effects(identity, bits) < 0) {
                throw new IllegalStateException("Cannot change side effects during an edit");
            }
            effectBits = bits;
        }
        super.setSideEffectSet(set);
    }

    @Deprecated
    @Override public boolean hasFastMode() { return !getSideEffectSet().doesApplyAny(); }

    @Deprecated
    @Override public void setFastMode(boolean fast) {
        setSideEffectSet(fast ? SideEffectSet.none() : SideEffectSet.defaults());
    }

    // SessionManager supplies the initial configuration before attachment.
    // Once live, both APIs observe the same explicit settings and permission caps.
    private int limit(boolean timeout, boolean update, int value) {
        if (bindingId == 0 || liveServer() == null) return value;
        long result = SessionPolicy.limit(identity, timeout, update, value);
        if (result == Long.MIN_VALUE) throw new IllegalStateException("Cannot change limits during an edit");
        return (int) result;
    }

    @Override public int getBlockChangeLimit() { return limit(false, false, super.getBlockChangeLimit()); }

    @Override public void setBlockChangeLimit(int value) {
        super.setBlockChangeLimit(limit(false, true, value));
    }

    @Override public int getTimeout() { return limit(true, false, super.getTimeout()); }

    @Override public void setTimeout(int value) {
        super.setTimeout(limit(true, true, value));
    }

    @Override public Mask getMask() {
        Mask previous = super.getMask();
        if (bindingId == 0 || liveServer() == null) return previous;
        long version = SessionMasks.version(identity);
        if (version < 0) return previous;
        if (version == 0) {
            super.setMask(null);
        } else if (!(previous instanceof LiveMask view && view.matches(this, version))) {
            super.setMask(new LiveMask(this, version));
        }
        return super.getMask();
    }

    @Override public void setMask(Mask mask) {
        if (bindingId != 0 && liveServer() != null) {
            if (mask instanceof LiveMask view) {
                if (view == getMask()) return;
                throw new IllegalArgumentException("Cannot import a stale or foreign command mask");
            }
            boolean changed;
            if (mask == null) changed = SessionMasks.install(identity, 0);
            else if (mask == Masks.alwaysTrue()) changed = SessionMasks.install(identity, 1);
            else if (mask == Masks.negate(Masks.alwaysTrue())) changed = SessionMasks.install(identity, 2);
            else changed = SessionMasks.plugin(identity, bindingId);
            if (!changed) throw new IllegalStateException("Cannot change the mask during an edit");
        }
        super.setMask(mask);
    }

    @Override public Mask maskForCommand(long binding) {
        return bindingId == binding && liveServer() != null ? super.getMask() : null;
    }

    @Override public ClipboardHolder getClipboard() throws EmptyClipboardException {
        if (bindingId != 0 && liveServer() != null) super.setClipboard(copies.current());
        return super.getClipboard();
    }

    @Override public void setClipboard(ClipboardHolder value) {
        if (bindingId != 0 && liveServer() != null) copies.replace(value);
        super.setClipboard(value);
    }

    @Override public boolean synchronizeClipboard(long version, boolean after) {
        if (bindingId == 0 || liveServer() == null || !copies.synchronize(version, after)) return false;
        if (after) super.setClipboard(copies.alias());
        return true;
    }

    private long snapshotVersion;

    @Override public SnapshotInfo getSnapshotExperimental() {
        if (bindingId == 0 || liveServer() == null) return super.getSnapshotExperimental();
        long status = SessionSnapshots.current(identity, snapshotVersion, EMPTY);
        if (status == 0) {
            snapshotVersion = 0;
            super.setSnapshotExperimental(null);
        } else if (status < -1) {
            // One native record with a 17-byte header and a bounded UTF-8 name.
            if (status > -18 || status < -(65536 + 17)) {
                throw new IllegalStateException("Invalid session snapshot");
            }
            byte[] data = new byte[(int) -status];
            long version = SessionSnapshots.current(identity, snapshotVersion, data);
            if (version <= 0 || version == snapshotVersion) {
                throw new IllegalStateException("Session snapshot changed while reading");
            }
            try {
                super.setSnapshotExperimental(SnapshotFiles.readInfo(ByteBuffer.wrap(data)));
            } catch (IOException cause) {
                throw new UncheckedIOException(cause);
            }
            snapshotVersion = version;
        }
        // The JVM retains plugin-supplied objects and unchanged command records.
        return super.getSnapshotExperimental();
    }

    @Override public void setSnapshotExperimental(SnapshotInfo snapshot) {
        if (bindingId != 0 && liveServer() != null) {
            byte[] name = EMPTY;
            var uri = snapshot == null ? null : snapshot.getName();
            if (uri != null && "snapfs".equals(uri.getScheme()) && uri.isOpaque()
                    && uri.getRawFragment() == null && uri.getRawSchemeSpecificPart().length() <= 3 * 65536) {
                String decoded = uri.getSchemeSpecificPart();
                if (decoded.length() <= 65536 && StandardCharsets.UTF_8.newEncoder().canEncode(decoded)) {
                    byte[] encoded = decoded.getBytes(StandardCharsets.UTF_8);
                    if (encoded.length <= 65536) name = encoded;
                }
            }
            // A plugin may retain a foreign URI. Only null selects the latest backup.
            if (!SessionSnapshots.assign(identity, snapshot == null, name)) {
                throw new IllegalStateException("Cannot change a snapshot during a live edit");
            }
            snapshotVersion = 0;
        }
        super.setSnapshotExperimental(snapshot);
    }

    @Override public ZoneId getTimeZone() {
        ZoneId current = super.getTimeZone();
        if (bindingId == 0 || liveServer() == null) return current;
        String name = SessionZone.read(uid);
        if (!name.isEmpty() && !name.equals(current.getId())) {
            ZoneId resolved = ZoneId.of(name);
            if (!resolved.equals(current)) super.setTimezone(resolved);
        }
        return super.getTimeZone();
    }

    @Override public void setTimezone(ZoneId zone) {
        if (bindingId != 0 && liveServer() != null && !SessionZone.store(uid, zone.getId())) {
            throw new IllegalStateException("Cannot change the time zone during an edit");
        }
        super.setTimezone(zone);
    }

    @Deprecated
    @Override public EditSession.ReorderMode getReorderMode() {
        if (bindingId == 0 || liveServer() == null) return super.getReorderMode();
        return switch (SessionPolicy.reorder(identity, 0)) {
            case 1 -> EditSession.ReorderMode.MULTI_STAGE;
            case 2 -> EditSession.ReorderMode.FAST;
            case 3 -> EditSession.ReorderMode.NONE;
            default -> throw new IllegalStateException("Unknown command reorder mode");
        };
    }

    @Deprecated
    @Override public void setReorderMode(EditSession.ReorderMode mode) {
        if (bindingId != 0 && liveServer() != null && SessionPolicy.reorder(identity, mode.ordinal() + 1) < 0) {
            throw new IllegalStateException("Cannot change reorder mode during an edit");
        }
        super.setReorderMode(mode);
    }

    @Override public boolean hasSuperPickAxe() {
        if (bindingId == 0 || liveServer() == null) return super.hasSuperPickAxe();
        int state = ToolBindings.lookup(uid, "", bindingId);
        return state < 0 ? super.hasSuperPickAxe() : state != 0;
    }

    // Observe command writes only on demand. Same-value writes still carry a
    // new revision, while polling or changing worlds must not re-dirty a session.
    private void preference(int action) {
        if (bindingId == 0 || liveServer() == null) return;
        long stamp = PlayerSelection.preference(identity, action);
        if (stamp < 0) throw new IllegalStateException("Cannot access selector preference during a mutation");
        if (stamp == 0 || stamp == observedPreference) return;
        var types = RegionSelectorType.values();
        int code = (int) (stamp & 255);
        if (code < 1 || code > types.length) throw new IllegalStateException("Unknown selector preference");
        super.setDefaultRegionSelector(types[code - 1]);
        observedPreference = stamp;
    }

    @Override public RegionSelectorType getDefaultRegionSelector() {
        preference(0);
        return super.getDefaultRegionSelector();
    }

    @Override public void setDefaultRegionSelector(RegionSelectorType type) {
        int action = java.util.Objects.requireNonNull(type).ordinal() + 1;
        if (bindingId == 0 || server.get() == null) super.setDefaultRegionSelector(type);
        else preference(action);
    }

    @Override public void postLoad() {
        preference(-1);
        super.postLoad();
        if (super.getDefaultRegionSelector() != null) assigned = null;
    }

    // A local setter can override the caller's view, never the transport.
    // Stop probing after successful negotiation or an explicit local decision.
    private boolean awaitCui = true;
    private boolean readingCui;

    private void observeCui() {
        if (!awaitCui || readingCui || bindingId == 0) return;
        var live = liveServer();
        if (live == null) return;
        readingCui = true;
        try {
            var player = live.getPlayerList().getPlayer(id);
            if (player == null || player.hasDisconnected()) return;
            var connection = player.connection;
            int version = CuiEvents.version(player);
            if (version < -1 || !awaitCui || bindingId == 0 || liveServer() != live
                    || live.getPlayerList().getPlayer(id) != player || player.connection != connection
                    || player.hasDisconnected()) return;
            awaitCui = false;
            super.setCUISupport(true);
            if (version >= 0) super.setCUIVersion(version);
        } finally {
            readingCui = false;
        }
    }

    @Override public void onIdle() {
        awaitCui = false;
        super.onIdle();
    }

    void resumeCui() { awaitCui = !super.hasCUISupport(); }

    @Override public void setCUISupport(boolean enabled) {
        awaitCui = false;
        super.setCUISupport(enabled);
    }

    @Override public boolean hasCUISupport() {
        observeCui();
        return super.hasCUISupport();
    }

    @Override public int getCUIVersion() {
        observeCui();
        return super.getCUIVersion();
    }

    @Override public void updateServerCUI(Actor actor) {
        var live = liveServer();
        if (live == null || bindingId == 0 || !actor.isPlayer()) return;
        var player = ((Player) actor).getFacet(CoreMcPlayer.class);
        if (player != null && live.getPlayerList().getPlayer(id) == player.getPlayer()) {
            super.updateServerCUI(actor);
        }
    }

    @Override public void dispatchCUISelection(Actor actor) {
        java.util.Objects.requireNonNull(actor);
        if (hasCUISupport()) refresh();
        super.dispatchCUISelection(actor);
    }

    @Override public void describeCUI(Actor actor) {
        java.util.Objects.requireNonNull(actor);
        if (!hasCUISupport()) return;
        refresh();
        super.describeCUI(actor);
    }

    @Override public boolean isDirty() {
        if (Thread.currentThread().threadId() == owner) preference(0);
        return super.isDirty();
    }

    @Override public boolean compareAndResetDirty() {
        if (Thread.currentThread().threadId() == owner) preference(0);
        return super.compareAndResetDirty();
    }

    private void refresh() {
        var live = liveServer();
        if (live == null) return;
        if (refreshing) throw new IllegalStateException("Recursive selection access");
        refreshing = true;
        try {
            var player = live.getPlayerList().getPlayer(id);
            if (player == null || player.hasDisconnected()) return;
            int count = PlayerSelection.read(identity, key, corners);
            if (count > key.length) {
                key = new byte[count];
                count = PlayerSelection.read(identity, key, corners);
            }
            if (count < -2 && count != Integer.MIN_VALUE && -count > corners.length) {
                corners = new int[-count];
                count = PlayerSelection.read(identity, key, corners);
            }
            if (count < 0 || count > key.length) {
                throw new IllegalStateException("The command selection is unavailable during a mutation");
            }
            if (count == 0) return;
            int words = SelectionFrame.length(corners);
            // Independent selector changes by a Java caller survive repeated reads.
            if (assigned != null && Arrays.equals(assigned, 0, assigned.length, key, 0, count)
                    && Arrays.equals(corners, 0, words, last, 0, last.length)) return;

            var dimension = Identifier.parse(new String(key, 0, count, StandardCharsets.UTF_8));
            var level = live.getLevel(ResourceKey.create(Registries.DIMENSION, dimension));
            if (level == null) throw new IllegalStateException("Selection world is no longer loaded");
            var world = FabricAdapter.get().fromNativeWorld(level);
            var previous = super.getRegionSelector(world);
            var restored = SelectionFrame.apply(world, previous, corners);
            if (restored != previous) super.setRegionSelector(world, restored);
            assigned = Arrays.copyOf(key, count);
            if (last.length != words) last = new int[words];
            System.arraycopy(corners, 0, last, 0, words);
            if (corners.length > 4096 && words < corners.length / 4) corners = new int[words];
        } finally {
            refreshing = false;
        }
    }

    @Override public RegionSelector getRegionSelector(World world) {
        refresh();
        return super.getRegionSelector(world);
    }

    @Override public void setRegionSelector(World world, RegionSelector selector) {
        refresh();
        super.setRegionSelector(world, selector);
    }

    @Override public World getSelectionWorld() {
        refresh();
        return super.getSelectionWorld();
    }

    @Override public boolean isSelectionDefined(World world) {
        refresh();
        return super.isSelectionDefined(world);
    }

    @Override public Region getSelection() throws IncompleteRegionException {
        refresh();
        return super.getSelection(super.getSelectionWorld());
    }

    @Override public Region getSelection(World world) throws IncompleteRegionException {
        refresh();
        return super.getSelection(world);
    }

    private static final PlacementType[] ANCHORS = PlacementType.values();
    private final int[] offset = new int[3];

    @Override public Placement getPlacement() {
        var current = super.getPlacement();
        if (bindingId == 0 || liveServer() == null) return current;
        int index = SessionPolicy.anchor(identity, offset);
        if (index < 0 || index >= ANCHORS.length) throw new IllegalStateException("Invalid placement anchor");
        var previous = current.offset();
        if (current.placementType() == ANCHORS[index] && previous.x() == offset[0]
                && previous.y() == offset[1] && previous.z() == offset[2]) return current;
        var replacement = new Placement(ANCHORS[index], BlockVector3.at(offset[0], offset[1], offset[2]));
        super.setPlacement(replacement);
        return replacement;
    }

    @Override public void setPlacement(Placement value) {
        if (value.placementType() != PlacementType.HERE && bindingId != 0 && liveServer() != null) {
            var point = value.offset();
            if (SessionPolicy.place(identity, value.placementType().ordinal(), point.x(), point.y(), point.z()) < 0) {
                throw new IllegalStateException("Cannot change placement during an edit");
            }
        }
        // Keep the public HERE rejection and the caller's object identity.
        super.setPlacement(value);
    }

    @Deprecated
    @Override public void setPlaceAtPos1(boolean enabled) {
        setPlacement(new Placement(enabled ? PlacementType.POS1 : PlacementType.PLAYER, BlockVector3.ZERO));
    }

    @Deprecated
    @Override public boolean isPlaceAtPos1() { return getPlacement().placementType() == PlacementType.POS1; }

    @Deprecated
    @Override public boolean togglePlacementPosition() {
        boolean enabled = !isPlaceAtPos1();
        setPlaceAtPos1(enabled);
        return enabled;
    }

    @Override public BlockVector3 getPlacementPosition(Actor actor) throws IncompleteRegionException {
        var anchor = getPlacement().placementType();
        if (anchor == PlacementType.POS1 || anchor == PlacementType.MIN || anchor == PlacementType.MAX) refresh();
        return super.getPlacementPosition(actor);
    }
}
