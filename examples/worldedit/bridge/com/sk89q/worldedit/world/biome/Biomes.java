// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.biome;

import com.sk89q.worldedit.util.WeightedChoice;
import com.sk89q.worldedit.util.function.LevenshteinDistance;
import com.sk89q.worldedit.world.registry.BiomeRegistry;
import java.util.Collection;
import java.util.Objects;

/** Display-name lookup for legacy plugins. Current registry lookups use IDs. */
@Deprecated
public final class Biomes {
    private Biomes() {}

    @Deprecated
    public static BiomeType findBiomeByName(Collection<BiomeType> biomes, String name, BiomeRegistry registry) {
        Objects.requireNonNull(biomes);
        Objects.requireNonNull(name);
        Objects.requireNonNull(registry);
        var metric = new LevenshteinDistance(name, false, LevenshteinDistance.STANDARD_CHARS);
        var names = new WeightedChoice<BiomeType>(type -> {
            var data = registry.getData(type);
            return data == null ? null : metric.apply(data.getName());
        }, 0);
        for (BiomeType type : biomes) names.consider(type);
        return names.getChoice().filter(choice -> choice.getScore() <= 1)
                .map(WeightedChoice.Choice::getValue).orElse(null);
    }
}
