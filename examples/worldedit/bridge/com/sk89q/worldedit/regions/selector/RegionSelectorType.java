// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions.selector;

import com.sk89q.worldedit.regions.RegionSelector;
import java.util.function.Supplier;

/** Saved selector kinds. Order also defines the PlayerSelection preference codes. */
public enum RegionSelectorType {
    CUBOID(CuboidRegionSelector.class, CuboidRegionSelector::new),
    EXTENDING_CUBOID(ExtendingCuboidRegionSelector.class, ExtendingCuboidRegionSelector::new),
    CYLINDER(CylinderRegionSelector.class, CylinderRegionSelector::new),
    SPHERE(SphereRegionSelector.class, SphereRegionSelector::new),
    ELLIPSOID(EllipsoidRegionSelector.class, EllipsoidRegionSelector::new),
    POLYGON(Polygonal2DRegionSelector.class, Polygonal2DRegionSelector::new),
    CONVEX_POLYHEDRON(ConvexPolyhedralRegionSelector.class, ConvexPolyhedralRegionSelector::new);

    private final Class<? extends RegionSelector> type;
    private final Supplier<RegionSelector> factory;

    RegionSelectorType(Class<? extends RegionSelector> type, Supplier<RegionSelector> factory) {
        this.type = type;
        this.factory = factory;
    }

    public Class<? extends RegionSelector> getSelectorClass() { return type; }
    public RegionSelector createSelector() { return factory.get(); }
}
