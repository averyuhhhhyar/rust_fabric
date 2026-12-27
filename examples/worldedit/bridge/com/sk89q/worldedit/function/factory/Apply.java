// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.factory;

import com.sk89q.worldedit.function.Contextual;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.regions.Region;

/** Both public spellings have the same behavior and independent class descriptors. */
@Deprecated
public class Apply implements Contextual<Operation> {
    private final ApplyRegion delegate;

    public Apply(Contextual<? extends RegionFunction> function) { delegate = new ApplyRegion(function); }

    public Apply(Region region, Contextual<? extends RegionFunction> function) {
        delegate = new ApplyRegion(region, function);
    }

    @Override public Operation createFromContext(EditContext context) { return delegate.createFromContext(context); }
    @Override public String toString() { return delegate.toString(); }
}
