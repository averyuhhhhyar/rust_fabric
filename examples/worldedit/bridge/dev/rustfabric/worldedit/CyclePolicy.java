// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.CoreMcPermissionsProvider;
import net.minecraft.commands.CommandSourceStack;

/** Consult the mutable platform configuration on the thread handling this click. */
public final class CyclePolicy {
    private CyclePolicy() {}

    public static int access(CommandSourceStack source, String blockId) {
        var player = source.getPlayer();
        if (player == null || player.hasDisconnected()) return -1;
        var provider = CoreMcPermissionsProvider.current();
        if (!provider.hasPermission(player, "worldedit.tool.data-cycler")) return -1;
        var allowed = WorldEdit.getInstance().getConfiguration().allowedDataCycleBlocks;
        if (allowed.isEmpty() || allowed.contains(blockId)) return 0;
        // The command checks its Fabric override node separately after this callback.
        return provider.hasPermission(player, "worldedit.override.data-cycler") ? 1 : -1;
    }
}
