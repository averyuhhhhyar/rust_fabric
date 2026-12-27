// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.registry.Keyed;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.registry.Registries;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/** JVM services supplied by a WorldEdit platform. */
public interface Platform extends Keyed {
    ResourceLoader getResourceLoader();
    TranslationManager getTranslationManager();
    Registries getRegistries();
    int getDataVersion();
    DataFixer getDataFixer();
    boolean isValidMobType(String type);
    void reload();
    int schedule(long delay, long period, Runnable task);
    default Watchdog getWatchdog() { return null; }
    List<? extends World> getWorlds();
    Player matchPlayer(Player player);
    World matchWorld(World world);

    @Deprecated
    default void registerGameHooks() { setGameHooksEnabled(true); }
    void setGameHooksEnabled(boolean enabled);
    LocalConfiguration getConfiguration();
    String getVersion();
    String getPlatformName();
    String getPlatformVersion();

    @NonAbstractForCompatibility(delegateName = "getPlatformName", delegateParams = {})
    @Override
    default String id() {
        return "legacy:" + getPlatformName().toLowerCase(Locale.ROOT).replaceAll("[^a-z_.-]", "_");
    }

    Map<Capability, Preference> getCapabilities();
    Set<SideEffect> getSupportedSideEffects();
    long getTickCount();
}
