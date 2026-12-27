// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcPlatform;
import com.sk89q.worldedit.extension.platform.Capability;
import net.minecraft.server.level.ServerPlayer;

public interface CoreMcPermissionsProvider {
    private static CoreMcPlatform getCoreMcPlatform() {
        var selected = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.PERMISSIONS);
        if (selected instanceof CoreMcPlatform platform) return platform;
        throw new IllegalStateException("Non-CoreMcPlatform is being used for capability "
            + Capability.PERMISSIONS + ": " + selected.getClass());
    }

    static CoreMcPermissionsProvider current() {
        return getCoreMcPlatform().getPermissionsProvider();
    }

    static void setCurrent(CoreMcPermissionsProvider provider) {
        getCoreMcPlatform().setPermissionsProvider(provider);
    }

    boolean hasPermission(ServerPlayer player, String permission);
    void registerPermission(String permission);
}
