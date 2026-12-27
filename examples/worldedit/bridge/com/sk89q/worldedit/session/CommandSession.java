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
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.item.ItemType;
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

/** A live player's JVM selection view. Command state stays on the owner thread. */
final class CommandSession extends LocalSession implements ToolInput.Owner {
    private static final AtomicLong NEXT = new AtomicLong();
    private final String uid;
    private volatile long bindingId;
    private boolean customBindings;
    private final WeakReference<MinecraftServer> server;
    private final long owner = Thread.currentThread().threadId();
    private final UUID id;
    private final byte[] identity;
    private final int[] corners = new int[8];
    private final int[] last = new int[8];
    private byte[] key = new byte[64];
    private byte[] assigned;
    private boolean refreshing;

    CommandSession(MinecraftServer server, UUID id) {
        this.server = new WeakReference<>(server);
        this.id = id;
        uid = id.toString();
        identity = uid.getBytes(StandardCharsets.UTF_8);
    }

    // Initial defaults are already configured by the command path. Publish
    // only changes made after this session wins the insertion race.
    void attach() { bindingId = NEXT.incrementAndGet(); }

    void detach() {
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
            if (count < 0 || count > key.length) {
                throw new IllegalStateException("The command selection is unavailable during a mutation");
            }
            if (count == 0) return;
            // Independent selector changes by a Java caller survive repeated reads.
            if (assigned != null && Arrays.equals(assigned, 0, assigned.length, key, 0, count)
                    && Arrays.equals(corners, last)) return;

            var dimension = Identifier.parse(new String(key, 0, count, StandardCharsets.UTF_8));
            var level = live.getLevel(ResourceKey.create(Registries.DIMENSION, dimension));
            if (level == null) throw new IllegalStateException("Selection world is no longer loaded");
            var world = FabricAdapter.get().fromNativeWorld(level);
            var selector = super.getRegionSelector(world);
            if (selector.getClass() == CuboidRegionSelector.class) {
                selector.clear();
            } else {
                selector = new CuboidRegionSelector(world);
                super.setRegionSelector(world, selector);
            }
            // Only cuboid and extending-cuboid corners have an exact typed projection.
            if (corners[1] > 0) {
                if ((corners[1] & 1) != 0) selector.selectPrimary(point(2), null);
                if ((corners[1] & 2) != 0) selector.selectSecondary(point(5), null);
            }
            assigned = Arrays.copyOf(key, count);
            System.arraycopy(corners, 0, last, 0, last.length);
        } finally {
            refreshing = false;
        }
    }

    private BlockVector3 point(int i) { return BlockVector3.at(corners[i], corners[i + 1], corners[i + 2]); }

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
