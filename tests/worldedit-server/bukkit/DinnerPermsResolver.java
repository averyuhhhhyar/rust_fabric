// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.wepif;

import dev.rustfabric.permissions.Rules;
import java.util.function.ToIntFunction;
import org.bukkit.OfflinePlayer;
import org.bukkit.Server;
import org.bukkit.permissions.Permissible;

/** Only the host access needed by the upstream Bukkit unit tests. Never installed in a game. */
public final class DinnerPermsResolver {
    private final Server server;

    public DinnerPermsResolver(Server server) {
        this.server = server;
    }

    public boolean hasPermission(OfflinePlayer player, String permission) {
        return check(player, permission, false);
    }

    public boolean inGroup(OfflinePlayer player, String group) {
        return check(player, group, true);
    }

    private boolean check(OfflinePlayer player, String key, boolean group) {
        if (player == null) return false;
        Permissible source = player instanceof Permissible p ? p : player.getPlayer();
        if (source == null) return false;
        ToIntFunction<String> lookup = name -> {
            if (source.isPermissionSet(name)) return source.hasPermission(name) ? 1 : -1;
            if (group) return 0;
            var permission = server.getPluginManager().getPermission(name);
            return permission != null && permission.getDefault().getValue(source.isOp()) ? 1 : 0;
        };
        return Rules.check(lookup, key, group);
    }
}
