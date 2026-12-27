// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.block;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.math.BlockVector3;

public class Counter implements RegionFunction {
    private int count;

    public int getCount() { return count; }

    @Override public boolean apply(BlockVector3 position) throws WorldEditException {
        count++;
        return false;
    }
}
