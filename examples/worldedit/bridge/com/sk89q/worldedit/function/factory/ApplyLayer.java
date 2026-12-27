// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.factory;

import com.sk89q.worldedit.function.Contextual;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.LayerFunction;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.visitor.LayerVisitor;
import com.sk89q.worldedit.regions.FlatRegion;
import com.sk89q.worldedit.regions.NullRegion;
import com.sk89q.worldedit.regions.Regions;
import java.util.Objects;

public class ApplyLayer implements Contextual<Operation> {
    private final FlatRegion fallback;
    private final Contextual<? extends LayerFunction> function;

    public ApplyLayer(Contextual<? extends LayerFunction> function) {
        this(Regions.asFlatRegion(new NullRegion()), function);
    }

    public ApplyLayer(FlatRegion region, Contextual<? extends LayerFunction> function) {
        fallback = Objects.requireNonNull(region, "region");
        this.function = Objects.requireNonNull(function, "function");
    }

    @Override public Operation createFromContext(EditContext context) {
        var region = Regions.asFlatRegion(Objects.requireNonNullElse(context.getRegion(), fallback));
        return new LayerVisitor(region, Regions.minimumBlockY(region), Regions.maximumBlockY(region),
            function.createFromContext(context));
    }

    @Override public String toString() { return "set " + function; }
}
