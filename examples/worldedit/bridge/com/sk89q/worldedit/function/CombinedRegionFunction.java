// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.math.BlockVector3;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;

public class CombinedRegionFunction implements RegionFunction {
    private final List<RegionFunction> actions = new ArrayList<>();

    public CombinedRegionFunction() {}
    public CombinedRegionFunction(Collection<RegionFunction> functions) { actions.addAll(functions); }
    public CombinedRegionFunction(RegionFunction... functions) { this(Arrays.asList(functions)); }

    public void add(Collection<RegionFunction> functions) { actions.addAll(functions); }
    public void add(RegionFunction... functions) { add(Arrays.asList(functions)); }

    @Override
    public boolean apply(BlockVector3 point) throws WorldEditException {
        boolean changed = false;
        // Continue after a successful copy so the source callback also runs.
        for (var action : actions) changed |= action.apply(point);
        return changed;
    }
}
