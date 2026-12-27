// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.coremc.CoreMcAdapter;
import com.sk89q.worldedit.coremc.CoreMcPermissionsProvider;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.AbstractPlatform;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.MultiUserPlatform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.extension.platform.Watchdog;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.World;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import net.minecraft.SharedConstants;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;

/** Process services do not retain a level. Server access is only valid on the owning thread. */
public abstract class CoreMcPlatform extends AbstractPlatform implements MultiUserPlatform {
    private final CoreMcConfiguration config;
    private final ResourceLoader resources;
    private final CoreMcRegistries registries;
    private final CoreMcTransmogrifier states;
    private final String version;
    private volatile MinecraftServer attached;
    private CoreMcWatchdog watchdog;
    private volatile CoreMcPermissionsProvider permissions;
    private volatile boolean hooks;
    private boolean cui;
    private CoreMcDataFixer fixer;
    private TranslationManager translations;

    @SuppressWarnings("this-escape")
    protected CoreMcPlatform(Path directory, String version) {
        this.version = Objects.requireNonNull(version);
        this.config = new CoreMcConfiguration(directory, true);
        this.resources = name -> {
            Path path = directory.resolve(name).normalize();
            if (!path.startsWith(directory)) throw new IllegalArgumentException("Invalid resource path");
            return path;
        };
        registries = new CoreMcRegistries(this);
        states = new CoreMcTransmogrifier(this);
    }

    protected final void attach(MinecraftServer server, boolean cui) {
        if (!server.isSameThread()) throw new IllegalStateException("Server thread required");
        if (attached != null) throw new IllegalStateException("Server already attached");
        this.cui = cui;
        if (server instanceof net.minecraft.server.dedicated.DedicatedServer) {
            watchdog = new CoreMcWatchdog(server);
        }
        attached = server;
    }

    protected final void enableStateIds() { BlockStateIdAccess.Resolver.bind(new CoreMcStateIds(states)); }

    protected final boolean owns(MinecraftServer server) { return attached == server && server.isSameThread(); }

    protected final void detach(MinecraftServer server) {
        if (!owns(server)) return;
        attached = null;
        if (watchdog != null) watchdog.detach();
        watchdog = null;
        cui = false;
        registries.invalidateTags();
    }

    @Override public Watchdog getWatchdog() {
        MinecraftServer server = attached;
        return server != null && server.isSameThread() ? watchdog : null;
    }

    private MinecraftServer server() {
        MinecraftServer server = attached;
        if (server == null || !server.isSameThread()) throw new IllegalStateException("No active server on this thread");
        return server;
    }

    public abstract CoreMcAdapter getAdapter();
    public RegistryAccess serverRegistryAccess() { return server().registryAccess(); }
    public CoreMcPermissionsProvider getPermissionsProvider() { return permissions; }
    public void setPermissionsProvider(CoreMcPermissionsProvider value) { permissions = Objects.requireNonNull(value); }
    public boolean isHookingEvents() { return hooks; }
    public CoreMcTransmogrifier getTransmogrifier() { return states; }

    @Override public void setGameHooksEnabled(boolean value) { hooks = value; }
    @Override public CoreMcConfiguration getConfiguration() { return config; }
    @Override public ResourceLoader getResourceLoader() { return resources; }
    @Override public CoreMcRegistries getRegistries() { return registries; }
    @Override public int getDataVersion() { return SharedConstants.getCurrentVersion().dataVersion().version(); }
    @Override public String getVersion() { return version; }
    @Override public String getPlatformVersion() { return version; }
    @Override public long getTickCount() { return server().getTickCount(); }

    @Override public void reload() {
        config.load();
        TranslationManager current;
        synchronized (this) { current = translations; }
        if (current != null) current.reload();
    }

    @Override public synchronized TranslationManager getTranslationManager() {
        if (translations == null) {
            try {
                var unpacker = new ArchiveUnpacker(resources.getLocalResource(".archive-unpack"));
                var initial = new TranslationManager(unpacker, new ResourceLoader() {
                    // Unqualified language files from other mods must not shadow
                    // our packaged WorldEdit catalog on a shared classpath.
                    @Override public java.net.URL getRootResource(String path) { return null; }
                    @Override public Path getLocalResource(String path) { return resources.getLocalResource(path); }
                });
                initial.reload();
                translations = initial;
            } catch (IOException failure) {
                throw new UncheckedIOException(failure);
            }
        }
        return translations;
    }

    @Override
    public synchronized DataFixer getDataFixer() {
        if (fixer == null) fixer = new CoreMcDataFixer(this, getDataVersion());
        return fixer;
    }

    @Override
    public boolean isValidMobType(String type) {
        return BuiltInRegistries.ENTITY_TYPE.containsKey(Identifier.parse(type));
    }

    @Override
    public List<? extends World> getWorlds() {
        List<World> worlds = new ArrayList<>();
        for (var level : server().getAllLevels()) worlds.add(getAdapter().fromNativeWorld(level));
        return worlds;
    }

    @Override
    public Collection<Actor> getConnectedUsers() {
        List<Actor> players = new ArrayList<>();
        for (var player : server().getPlayerList().getPlayers()) players.add(getAdapter().fromNativePlayer(player));
        return players;
    }

    @Override
    public Player matchPlayer(Player requested) {
        var players = server().getPlayerList();
        if (requested instanceof CoreMcPlayer live) {
            var current = live.getPlayer();
            return players.getPlayer(current.getUUID()) == current ? live : null;
        }
        var match = players.getPlayerByName(requested.getName());
        return match == null ? null : getAdapter().fromNativePlayer(match);
    }

    @Override
    public World matchWorld(World requested) {
        if (requested instanceof CoreMcWorld live) {
            return live.isValid() && live.getWorld().getServer() == server() ? live : null;
        }
        for (World world : getWorlds()) {
            if (world.getName().equals(requested.getName())) return world;
        }
        return null;
    }

    // As on the upstream CoreMcPlatform, scheduling is unsupported. The lifecycle
    // callback runs session maintenance directly on the server's thread.
    @Override public int schedule(long delay, long period, Runnable task) { return -1; }

    @Override
    public Map<Capability, Preference> getCapabilities() {
        var offers = new java.util.EnumMap<Capability, Preference>(Capability.class);
        offers.put(Capability.CONFIGURATION, Preference.PREFER_OTHERS);
        offers.put(Capability.GAME_HOOKS, Preference.NORMAL);
        offers.put(Capability.USER_COMMANDS, Preference.NORMAL);
        offers.put(Capability.PERMISSIONS, Preference.NORMAL);
        offers.put(Capability.WORLD_EDITING, Preference.PREFERRED);
        if (cui) offers.put(Capability.WORLDEDIT_CUI, Preference.NORMAL);
        return offers;
    }

    @Override
    public Set<SideEffect> getSupportedSideEffects() {
        return Set.of(SideEffect.VALIDATION, SideEffect.ENTITY_AI, SideEffect.LIGHTING,
            SideEffect.NEIGHBORS, SideEffect.UPDATE);
    }
}
