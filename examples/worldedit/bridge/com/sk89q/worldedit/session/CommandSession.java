// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.RegionSelector;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.PlayerSelection;
import java.lang.ref.WeakReference;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.UUID;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;

/** A live player's JVM selection view. Command state stays on the owner thread. */
final class CommandSession extends LocalSession {
    private final WeakReference<MinecraftServer> server;
    private final long owner = Thread.currentThread().threadId();
    private final UUID id;
    private final byte[] identity;
    private final int[] corners = new int[8];
    private final int[] last = new int[8];
    private byte[] key = new byte[64];
    private byte[] assigned;
    private boolean refreshing;

    CommandSession(CoreMcPlayer actor) {
        var player = actor.getPlayer();
        server = new WeakReference<>(player.level().getServer());
        id = player.getUUID();
        identity = id.toString().getBytes(StandardCharsets.UTF_8);
    }

    void detach() { server.clear(); }

    private void refresh() {
        var live = server.get();
        if (live == null) return;
        if (Thread.currentThread().threadId() != owner || !live.isSameThread()) {
            throw new IllegalStateException("A live selection requires its server thread");
        }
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
