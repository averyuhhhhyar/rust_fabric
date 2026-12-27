// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.command.tool;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.World;

public interface BlockTool extends Tool {
    static World requireWorld(Location clicked) {
        if (clicked.getExtent() instanceof World world) return world;
        throw new IllegalArgumentException("Location is not in a world: " + clicked);
    }

    static EditSession createEditSession(Player player, LocalSession session, Location clicked) {
        World previous = session.getWorldOverride();
        session.setWorldOverride(requireWorld(clicked));
        try {
            return session.createEditSession(player);
        } finally {
            session.setWorldOverride(previous);
        }
    }

    @Deprecated
    default boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked) {
        return actPrimary(server, config, player, session, clicked, null);
    }

    @NonAbstractForCompatibility(delegateName = "actPrimary",
        delegateParams = {Platform.class, LocalConfiguration.class, Player.class, LocalSession.class, Location.class})
    default boolean actPrimary(Platform server, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        return actPrimary(server, config, player, session, clicked);
    }
}
