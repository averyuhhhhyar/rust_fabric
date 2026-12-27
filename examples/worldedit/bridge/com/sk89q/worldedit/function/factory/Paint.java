// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.factory;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.extent.NullExtent;
import com.sk89q.worldedit.function.Contextual;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.GroundFunction;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.mask.ExistingBlockMask;
import com.sk89q.worldedit.function.mask.NoiseFilter2D;
import com.sk89q.worldedit.function.operation.Operation;
import com.sk89q.worldedit.function.visitor.LayerVisitor;
import com.sk89q.worldedit.math.noise.RandomNoise;
import com.sk89q.worldedit.regions.NullRegion;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.Regions;
import java.util.Objects;

public class Paint implements Contextual<Operation> {
    private final Extent destination;
    private final Region fallback;
    private final Contextual<? extends RegionFunction> function;
    private final double density;

    public Paint(Contextual<? extends RegionFunction> function, double density) {
        this(new NullExtent(), new NullRegion(), function, density);
    }

    public Paint(Extent destination, Region region, Contextual<? extends RegionFunction> function, double density) {
        this.destination = Objects.requireNonNull(destination, "destination");
        fallback = Objects.requireNonNull(region, "region");
        this.function = Objects.requireNonNull(function, "function");
        this.density = density;
        // Validate immediately. Each created visitor owns a fresh random stream.
        newMask();
    }

    private NoiseFilter2D newMask() { return new NoiseFilter2D(new RandomNoise(), density); }

    @Override public Operation createFromContext(EditContext context) {
        var target = Objects.requireNonNullElse(context.getDestination(), destination);
        var region = Objects.requireNonNullElse(context.getRegion(), fallback);
        var ground = new GroundFunction(new ExistingBlockMask(target), function.createFromContext(context));
        var visitor = new LayerVisitor(Regions.asFlatRegion(region), Regions.minimumBlockY(region),
            Regions.maximumBlockY(region), ground);
        visitor.setMask(newMask());
        return visitor;
    }

    @Override public String toString() { return "scatter " + function; }
}
