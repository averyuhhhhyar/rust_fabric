// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.function.factory;

import com.sk89q.worldedit.function.Contextual;
import com.sk89q.worldedit.function.EditContext;
import com.sk89q.worldedit.function.RegionFunction;
import com.sk89q.worldedit.function.biome.BiomeReplace;
import com.sk89q.worldedit.function.pattern.BiomePattern;

public class BiomeFactory implements Contextual<RegionFunction> {
    private final BiomePattern pattern;

    public BiomeFactory(BiomePattern pattern) { this.pattern = pattern; }

    @Override public RegionFunction createFromContext(EditContext context) {
        return new BiomeReplace(context.getDestination(), pattern);
    }

    @Override public String toString() { return "set biome"; }
}
