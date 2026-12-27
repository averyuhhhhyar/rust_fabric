// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.regions;

public final class Regions {
    private Regions() {}

    public static double minimumY(Region region) { return minimumBlockY(region); }
    public static double maximumY(Region region) { return maximumBlockY(region); }
    public static int minimumBlockY(Region region) { return region.getMinimumPoint().y(); }
    public static int maximumBlockY(Region region) { return region.getMaximumPoint().y(); }
    public static FlatRegion asFlatRegion(Region region) {
        return region instanceof FlatRegion flat ? flat : CuboidRegion.makeCuboid(region);
    }
}
