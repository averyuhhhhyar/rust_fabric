// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

import com.sk89q.worldedit.world.World;

public abstract class AbstractFlatRegion extends AbstractRegion implements FlatRegion {
    protected AbstractFlatRegion(World world) { super(world); }
    @Override public int getMinimumY() { return getMinimumPoint().y(); }
    @Override public int getMaximumY() { return getMaximumPoint().y(); }
}
