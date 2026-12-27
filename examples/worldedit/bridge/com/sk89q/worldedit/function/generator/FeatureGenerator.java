// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.generator;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;

public class FeatureGenerator implements RegionFunction {
    private final EditSession session;
    private final ConfiguredFeatureType feature;

    public FeatureGenerator(EditSession session, ConfiguredFeatureType feature) {
        this.session = session;
        this.feature = feature;
    }

    @Override public boolean apply(BlockVector3 point) throws WorldEditException {
        return session.getWorld().generateFeature(feature, session, point);
    }
}
