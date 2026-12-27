// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.command.tool.BlockTool;
import com.sk89q.worldedit.command.tool.NavigationWand;
import com.sk89q.worldedit.command.tool.SelectionWand;
import com.sk89q.worldedit.command.tool.SinglePickaxe;
import com.sk89q.worldedit.command.tool.Tool;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.item.ItemType;
import dev.rustfabric.worldedit.LiveEdits;
import dev.rustfabric.worldedit.PlayerSelection;
import dev.rustfabric.worldedit.ToolBindings;
import dev.rustfabric.worldedit.ToolInput;
import java.lang.ref.WeakReference;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicLong;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;

/** A live player's JVM selection view. Command state stays on the owner thread. */
final class CommandSession extends LocalSession implements ToolInput.Owner, LiveEdits.Owner {
    private static final AtomicLong NEXT = new AtomicLong();
    private final String uid;
    private volatile long bindingId;
    private boolean customBindings;
    private volatile LiveEdits history;
    private final WeakReference<MinecraftServer> server;
    private final long owner = Thread.currentThread().threadId();
    private final UUID id;
    private final byte[] identity;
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
    }

    // Initial defaults are already configured by the command path. Publish
    // only changes made after this session wins the insertion race.
    void attach() {
        bindingId = NEXT.incrementAndGet();
        history = new LiveEdits(this, uid, bindingId);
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
        long previous = bindingId;
        bindingId = 0;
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

    @Override public void publish(ItemType item, Tool tool) {
        // Only the exact built-in classes use the native fast path. An
        // overridden action must run on the caller's original Java object.
        int action = tool == null ? 0 : tool.getClass() == SelectionWand.class ? 1
            : tool.getClass() == NavigationWand.class ? 2 : 3;
        bind(item.id(), action);
    }

    @Override public void publishPickaxe(boolean enabled, BlockTool tool) {
        bind("", !enabled ? 4 : tool.getClass() == SinglePickaxe.class ? 5 : 6);
    }

    @Override public Tool resolve(ItemType item, Tool tool) {
        if (item == null || bindingId == 0 || liveServer() == null) return tool;
        return switch (ToolBindings.lookup(uid, item.id(), bindingId)) {
            case 0 -> null;
            case 1 -> tool != null && tool.getClass() == SelectionWand.class ? tool : new SelectionWand();
            case 2 -> tool != null && tool.getClass() == NavigationWand.class ? tool : new NavigationWand();
            default -> tool;
        };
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

    @Override public BlockVector3 getPlacementPosition(Actor actor) throws IncompleteRegionException {
        refresh();
        return super.getPlacementPosition(actor);
    }
}
