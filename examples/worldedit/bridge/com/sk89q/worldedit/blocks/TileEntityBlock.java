// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.blocks;

import com.sk89q.worldedit.world.NbtValued;

public interface TileEntityBlock extends NbtValued {
    String getNbtId();
}
