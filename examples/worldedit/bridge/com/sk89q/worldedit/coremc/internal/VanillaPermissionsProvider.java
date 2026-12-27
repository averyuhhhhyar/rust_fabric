// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.coremc.CoreMcPermissionsProvider;
import java.util.Objects;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.permissions.Permissions;
import net.minecraft.world.level.GameType;

/** Vanilla fallback when Fabric does not resolve a permission node. */
public final class VanillaPermissionsProvider implements CoreMcPermissionsProvider {
    private final CoreMcPlatform platform;

    public VanillaPermissionsProvider(CoreMcPlatform platform) {
        this.platform = Objects.requireNonNull(platform);
    }

    @Override
    public boolean hasPermission(ServerPlayer player, String permission) {
        var config = platform.getConfiguration();
        return config.cheatMode || player.permissions().hasPermission(Permissions.COMMANDS_GAMEMASTER)
            || (config.creativeEnable && player.gameMode.getGameModeForPlayer() == GameType.CREATIVE);
    }

    @Override
    public void registerPermission(String permission) {
        // Vanilla resolves the player's current command level for every query.
    }
}
