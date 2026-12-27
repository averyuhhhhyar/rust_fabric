// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.cui;

import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.SelectionOverlay;

public class ServerCUIHandler {
    private ServerCUIHandler() {}

    public static int getMaxServerCuiSize() { return 48; }

    public static BaseBlock createStructureBlock(Player player) {
        return SelectionOverlay.createStructureBlock(player);
    }
}
