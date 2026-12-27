// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.google.common.util.concurrent.ListeningExecutorService;
import com.google.common.util.concurrent.MoreExecutors;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.tool.BlockTool;
import com.sk89q.worldedit.command.tool.DoubleActionBlockTool;
import com.sk89q.worldedit.command.tool.DoubleActionTraceTool;
import com.sk89q.worldedit.command.tool.TraceTool;
import com.sk89q.worldedit.coremc.internal.CoreMcPlatform;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.BlockInteractEvent;
import com.sk89q.worldedit.event.platform.ConfigurationLoadEvent;
import com.sk89q.worldedit.event.platform.Interaction;
import com.sk89q.worldedit.event.platform.PlatformInitializeEvent;
import com.sk89q.worldedit.event.platform.PlatformReadyEvent;
import com.sk89q.worldedit.event.platform.PlatformUnreadyEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.event.platform.PlayerInputEvent;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.concurrency.EvenMoreExecutors;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.util.lifecycle.Lifecycled;
import com.sk89q.worldedit.util.lifecycle.SimpleLifecycled;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockType;
import dev.rustfabric.worldedit.PlatformSelection;
import java.util.ArrayList;
import java.util.Collection;
import java.util.EnumMap;
import java.util.HashMap;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicBoolean;

public class PlatformManager {
    private static final System.Logger LOG = System.getLogger(PlatformManager.class.getName());

    private final WorldEdit worldEdit;
    private final HashMap<Platform, Boolean> platforms = new HashMap<>();
    private final EnumMap<Capability, SimpleLifecycled<Platform>> preferred = new EnumMap<>(Capability.class);
    private ListeningExecutorService executor;
    private Platform idOwner;
    private long lifecycle;
    private final AtomicBoolean initialized = new AtomicBoolean();
    private boolean configured;
    private String firstSeenVersion;

    @SuppressWarnings("this-escape")
    public PlatformManager(WorldEdit worldEdit) {
        this.worldEdit = Objects.requireNonNull(worldEdit);
        for (var capability : Capability.values()) preferred.put(capability, SimpleLifecycled.invalid());
        worldEdit.getEventBus().register(this);
    }

    public synchronized void register(Platform platform) {
        platforms.put(Objects.requireNonNull(platform), false);
        lifecycle++;
        String version = platform.getVersion();
        if (firstSeenVersion == null) {
            firstSeenVersion = version;
        } else if (!firstSeenVersion.equals(version)) {
            LOG.log(System.Logger.Level.WARNING, "WorldEdit platform versions differ: {0} and {1}",
                firstSeenVersion, version);
        }
    }

    public synchronized boolean unregister(Platform platform) {
        if (platforms.remove(Objects.requireNonNull(platform)) == null) return false;
        stopped(platform);
        boolean reselect = false;
        Throwable failure = null;
        for (var capability : Capability.values()) {
            var slot = preferred.get(capability);
            var observed = slot.value().orElse(null);
            if (!platform.equals(observed)) continue;
            reselect = true;
            try {
                if (capability == Capability.GAME_HOOKS) platform.setGameHooksEnabled(false);
            } catch (RuntimeException | Error ex) {
                failure = ex; // GAME_HOOKS is the first capability.
            }
            try {
                if (slot.value().orElse(null) == observed) slot.invalidate();
            } catch (RuntimeException | Error ex) {
                // A failing observer must not leave this platform in other slots.
                if (failure == null) failure = ex;
                else if (failure != ex) failure.addSuppressed(ex);
            }
        }
        if (failure instanceof Error error) throw error;
        if (failure instanceof RuntimeException error) throw error;
        if (reselect) choosePreferred();
        return true;
    }

    public synchronized List<Platform> getPlatforms() { return new ArrayList<>(platforms.keySet()); }

    public synchronized Lifecycled<Platform> getPreferred(Capability capability) {
        return preferred.get(Objects.requireNonNull(capability));
    }

    public synchronized Platform queryCapability(Capability capability) {
        var platform = preferred.get(Objects.requireNonNull(capability)).value().orElse(null);
        if (platform == null) {
            throw new NoCapablePlatformException("No platform was found supporting " + capability.name());
        }
        return platform;
    }

    public LocalConfiguration getConfiguration() {
        return queryCapability(Capability.CONFIGURATION).getConfiguration();
    }

    public Collection<SideEffect> getSupportedSideEffects() {
        return queryCapability(Capability.WORLD_EDITING).getSupportedSideEffects();
    }

    public World getWorldForEditing(World base) {
        Objects.requireNonNull(base);
        World match = queryCapability(Capability.WORLD_EDITING).matchWorld(base);
        return match == null ? base : match;
    }

    @SuppressWarnings("unchecked")
    public <T extends Actor> T createProxyActor(T base) {
        if (!(Objects.requireNonNull(base) instanceof Player player)) return base;
        // These may be different providers, even when their players have the same UUID.
        var permissions = queryCapability(Capability.PERMISSIONS).matchPlayer(player);
        var cui = queryCapability(Capability.WORLDEDIT_CUI).matchPlayer(player);
        return (T) new PlayerProxy(player, permissions == null ? player : permissions,
            cui == null ? player : cui, getWorldForEditing(player.getWorld()));
    }

    public boolean isInitialized() { return initialized.get(); }

    @Subscribe
    public void handlePlatformsRegistered(PlatformsRegisteredEvent event) {
        choosePreferred();
        if (initialized.compareAndSet(false, true)) {
            worldEdit.getEventBus().post(new PlatformInitializeEvent());
        }
    }

    @Deprecated
    public void handlePlatformReady(PlatformReadyEvent event) {
        handlePlatformsRegistered(new PlatformsRegisteredEvent());
    }

    public synchronized ListeningExecutorService getExecutorService() {
        if (executor == null) throw new IllegalStateException("Currently invalid");
        return executor;
    }

    @Subscribe
    public synchronized void handleNewPlatformReady(PlatformReadyEvent event) {
        var platform = event.getPlatform();
        if (!platforms.containsKey(platform)) return;
        var editor = preferred.get(Capability.WORLD_EDITING).value().orElse(null);
        // Fabric already has a lazy, server-thread state resolver. Eager registration
        // belongs only to platforms that supply their IDs through BlockRegistry.
        if (editor != null && !(editor instanceof CoreMcPlatform) && idOwner == null) {
            long before = lifecycle;
            var registry = editor.getRegistries().getBlockRegistry();
            var states = new ArrayList<BlockState>();
            var ids = new ArrayList<Integer>();
            for (var type : BlockType.REGISTRY) {
                for (var state : type.getAllStates()) {
                    states.add(state);
                    ids.add(registry.getInternalBlockStateId(state).orElse(BlockStateIdAccess.invalidId()));
                }
            }
            // A registry callback may stop the provider while this snapshot is collected.
            if (before != lifecycle || preferred.get(Capability.WORLD_EDITING).value().orElse(null) != editor) return;
            try {
                for (int i = 0; i < states.size(); i++) BlockStateIdAccess.register(states.get(i), ids.get(i));
                idOwner = editor;
            } catch (RuntimeException | Error failure) {
                BlockStateIdAccess.clear();
                throw failure;
            }
        }
        lifecycle++;
        platforms.put(platform, true);
        if (executor == null) {
            executor = MoreExecutors.listeningDecorator(
                EvenMoreExecutors.newBoundedCachedThreadPool(0, 1, 20, "WorldEdit Task Executor - %s"));
        }
    }

    @Subscribe
    public synchronized void handleNewPlatformUnready(PlatformUnreadyEvent event) {
        var platform = event.getPlatform();
        if (platforms.replace(platform, false) != null) stopped(platform);
    }

    private void stopped(Platform platform) {
        lifecycle++;
        boolean active = platforms.containsValue(true);
        if (idOwner != null && (idOwner == platform || !active)) {
            BlockStateIdAccess.clear();
            idOwner = null;
        }
        if (active) return;
        var previous = executor;
        executor = null;
        if (previous != null) {
            for (Runnable task : previous.shutdownNow()) {
                if (task instanceof Future<?> pending) pending.cancel(false);
            }
        }
    }

    // Snapshot the candidates before consulting a provider. Its callback can
    // register or remove a platform while we read this capability.
    private Platform findMostPreferred(Capability capability) {
        var candidates = platforms.keySet().toArray(Platform[]::new);
        var offers = new byte[candidates.length];
        for (int i = 0; i < candidates.length; i++) {
            var preference = candidates[i].getCapabilities().get(capability);
            if (preference != null) offers[i] = (byte) (preference.ordinal() + 1);
        }
        int index = PlatformSelection.select(offers);
        if (index == -1) return null;
        if (index < 0 || index >= candidates.length) throw new IllegalStateException("Invalid platform selection");
        return candidates[index];
    }

    private synchronized void choosePreferred() {
        for (var capability : Capability.values()) {
            var selected = findMostPreferred(capability);
            if (selected == null) continue;
            var slot = preferred.get(capability);
            var previous = slot.value().orElse(null);
            slot.invalidate();
            if (slot.isValid() || !platforms.containsKey(selected)) continue;
            slot.newValue(selected);
            if (slot.value().orElse(null) != selected) continue;
            if (selected != previous && capability == Capability.GAME_HOOKS) {
                if (previous != null) previous.setGameHooksEnabled(false);
                selected.setGameHooksEnabled(true);
            }
        }
        if (!configured && preferred.get(Capability.CONFIGURATION).isValid()) {
            configured = true;
            var config = queryCapability(Capability.CONFIGURATION).getConfiguration();
            worldEdit.getEventBus().post(new ConfigurationLoadEvent(config));
        }
    }

    private void input(Player player, java.util.function.Consumer<LocalSession> dispatch) {
        var session = worldEdit.getSessionManager().get(player);
        Request.runWithRequest(() -> {
            Request.request().setSession(session);
            Request.request().setWorld(player.getWorld());
            dispatch.accept(session);
        });
    }

    @Subscribe
    public void handleBlockInteract(BlockInteractEvent event) {
        var actor = createProxyActor(event.getCause());
        var clicked = event.getLocation();
        if (!(actor instanceof Player player)) return;
        input(player, session -> {
            // Primary tool action is the use button. A super pickaxe takes
            // priority over a bound item's secondary action on a hit.
            boolean hit = event.getType() == Interaction.HIT;
            if (hit && session.hasSuperPickAxe() && player.isHoldingPickAxe()) {
                var pick = session.getSuperPickaxe();
                if (pick != null && pick.canUse(player)) {
                    if (pick.actPrimary(queryCapability(Capability.WORLD_EDITING), getConfiguration(),
                            player, session, clicked, event.getFace())) event.setCancelled(true);
                    return;
                }
            }
            var tool = session.getTool(player.getItemInHand(HandSide.MAIN_HAND).getType());
            if (hit && tool instanceof DoubleActionBlockTool block && tool.canUse(player)) {
                if (block.actSecondary(queryCapability(Capability.WORLD_EDITING), getConfiguration(),
                        player, session, clicked, event.getFace())) event.setCancelled(true);
            } else if (!hit && tool instanceof BlockTool block && tool.canUse(player)) {
                if (block.actPrimary(queryCapability(Capability.WORLD_EDITING), getConfiguration(),
                        player, session, clicked, event.getFace())) event.setCancelled(true);
            }
        });
    }

    @Subscribe
    public void handlePlayerInput(PlayerInputEvent event) {
        Player player = createProxyActor(event.getPlayer());
        input(player, session -> {
            var action = event.getInputType();
            var tool = session.getTool(player.getItemInHand(HandSide.MAIN_HAND).getType());
            boolean handled = switch (action) {
                case PRIMARY -> tool instanceof DoubleActionTraceTool trace && trace.canUse(player)
                    && trace.actSecondary(queryCapability(Capability.WORLD_EDITING), getConfiguration(), player, session);
                case SECONDARY -> tool instanceof TraceTool trace && trace.canUse(player)
                    && trace.actPrimary(queryCapability(Capability.WORLD_EDITING), getConfiguration(), player, session);
            };
            if (handled) event.setCancelled(true);
        });
    }
}
