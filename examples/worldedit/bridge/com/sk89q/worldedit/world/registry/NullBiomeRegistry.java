// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.biome.BiomeData;
import com.sk89q.worldedit.world.biome.BiomeType;

/** A biome with no platform metadata still has a translation key. */
public class NullBiomeRegistry implements BiomeRegistry {
    @Override
    public Component getRichName(BiomeType biome) {
        return TranslatableComponent.of(BundledRegistries.translationKey("biome", biome.id()));
    }

    @Override
    @Deprecated
    public BiomeData getData(BiomeType biome) { return null; }
}
