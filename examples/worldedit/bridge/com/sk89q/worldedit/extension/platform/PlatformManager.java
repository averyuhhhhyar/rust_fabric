// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.ConfigurationLoadEvent;
import com.sk89q.worldedit.event.platform.PlatformInitializeEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.PlatformSelection;
import java.util.ArrayList;
import java.util.Collection;
import java.util.EnumMap;
import java.util.HashSet;
import java.util.List;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.atomic.AtomicBoolean;

public class PlatformManager {
    private static final System.Logger LOG = System.getLogger(PlatformManager.class.getName());

    private final WorldEdit worldEdit;
    private final Set<Platform> platforms = new HashSet<>();
    private final EnumMap<Capability, Platform> preferred = new EnumMap<>(Capability.class);
    private final AtomicBoolean initialized = new AtomicBoolean();
    private boolean configured;
    private String firstSeenVersion;

    @SuppressWarnings("this-escape")
    public PlatformManager(WorldEdit worldEdit) {
        this.worldEdit = Objects.requireNonNull(worldEdit);
        worldEdit.getEventBus().register(this);
    }

    public synchronized void register(Platform platform) {
        platforms.add(Objects.requireNonNull(platform));
        String version = platform.getVersion();
        if (firstSeenVersion == null) {
            firstSeenVersion = version;
        } else if (!firstSeenVersion.equals(version)) {
            LOG.log(System.Logger.Level.WARNING, "WorldEdit platform versions differ: {0} and {1}",
                firstSeenVersion, version);
        }
    }

    public synchronized boolean unregister(Platform platform) {
        if (!platforms.remove(Objects.requireNonNull(platform))) return false;
        boolean reselect = false;
        for (var capability : Capability.values()) {
            if (platform.equals(preferred.get(capability))) {
                if (capability == Capability.GAME_HOOKS) platform.setGameHooksEnabled(false);
                preferred.remove(capability);
                reselect = true;
            }
        }
        if (reselect) choosePreferred();
        return true;
    }

    public synchronized List<Platform> getPlatforms() { return new ArrayList<>(platforms); }

    public synchronized Platform queryCapability(Capability capability) {
        var platform = preferred.get(Objects.requireNonNull(capability));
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

    // Hook callbacks can change later offers. Read one capability at a time
    // and keep HashSet encounter order independent of public list overrides.
    private Platform findMostPreferred(Capability capability) {
        var candidates = new Platform[platforms.size()];
        var offers = new byte[candidates.length];
        int i = 0;
        for (var platform : platforms) {
            candidates[i] = platform;
            var preference = platform.getCapabilities().get(capability);
            if (preference != null) offers[i] = (byte) (preference.ordinal() + 1);
            i++;
        }
        int index = PlatformSelection.select(offers);
        if (index == -1) return null;
        if (index < 0 || index >= i) throw new IllegalStateException("Invalid platform selection");
        return candidates[index];
    }

    private synchronized void choosePreferred() {
        for (var capability : Capability.values()) {
            var selected = findMostPreferred(capability);
            if (selected == null) continue;
            var previous = preferred.put(capability, selected);
            if (selected != previous && capability == Capability.GAME_HOOKS) {
                if (previous != null) previous.setGameHooksEnabled(false);
                selected.setGameHooksEnabled(true);
            }
        }
        if (!configured && preferred.containsKey(Capability.CONFIGURATION)) {
            configured = true;
            var config = queryCapability(Capability.CONFIGURATION).getConfiguration();
            worldEdit.getEventBus().post(new ConfigurationLoadEvent(config));
        }
    }
}
