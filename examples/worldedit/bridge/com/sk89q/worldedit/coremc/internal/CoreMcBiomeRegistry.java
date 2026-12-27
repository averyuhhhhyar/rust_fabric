// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.biome.BiomeData;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.registry.BiomeRegistry;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Util;

public final class CoreMcBiomeRegistry implements BiomeRegistry {
    @Override
    public Component getRichName(BiomeType type) {
        return TranslatableComponent.of(Util.makeDescriptionId("biome", Identifier.parse(type.id())));
    }

    @Deprecated
    @Override public BiomeData getData(BiomeType type) { return type::id; }
}
