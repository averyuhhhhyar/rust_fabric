// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.factory;

import com.sk89q.worldedit.function.Contextual;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.visitor.RegionVisitor;
import com.sk89q.worldedit.regions.NullRegion;
import com.sk89q.worldedit.regions.Region;
import java.util.Objects;

public class ApplyRegion implements Contextual<Operation> {
    private final Region fallback;
    private final Contextual<? extends RegionFunction> function;

    public ApplyRegion(Contextual<? extends RegionFunction> function) { this(new NullRegion(), function); }

    public ApplyRegion(Region region, Contextual<? extends RegionFunction> function) {
        fallback = Objects.requireNonNull(region, "region");
        this.function = Objects.requireNonNull(function, "function");
    }

    @Override public Operation createFromContext(EditContext context) {
        // Resolve the region before invoking the factory, which can rebind the context.
        var region = Objects.requireNonNullElse(context.getRegion(), fallback);
        return new RegionVisitor(region, function.createFromContext(context));
    }

    @Override public String toString() { return "set " + function; }
}
