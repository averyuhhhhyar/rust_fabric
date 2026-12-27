// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.mask;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import java.util.Objects;

public class RegionMask extends AbstractMask {
    private Region region;
    public RegionMask(Region initial) { region = initial; }
    public Region getRegion() { return region; }
    public void setRegion(Region value) { region = Objects.requireNonNull(value); }
    @Override public boolean test(BlockVector3 point) { return region.contains(point); }
}
