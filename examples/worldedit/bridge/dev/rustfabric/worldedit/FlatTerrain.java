// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.levelgen.FlatLevelSource;
import net.minecraft.world.level.levelgen.flat.FlatLayerInfo;
import net.minecraft.world.level.levelgen.flat.FlatLevelGeneratorSettings;

/**
 * For an undecorated flat world the features-stage result is exactly the
 * layers written by FlatLevelSource.buildTerrain, with air above the last.
 * No chunks, level instances, storage or asynchronous work are created.
 */
public final class FlatTerrain {
    private FlatTerrain() {}

    private static final int MAX_HEIGHT = 4096;
    private static final int MAX_LAYERS = 256;

    /** Return an empty identifier when exact regeneration cannot be proven. */
    public static String column(ServerLevel level, int first, int[] states) {
        var server = level.getServer();
        if (!server.isSameThread() || !server.isRunning() || server.isStopped()
                || server.getLevel(level.dimension()) != level) return "";
        if (states.length == 0 || states.length > MAX_HEIGHT || first < level.getMinY()
                || (long) first + states.length - 1 > level.getMaxY()) return "";

        var chunks = level.getChunkSource();
        var generator = chunks.getGenerator();
        if (generator.getClass() != FlatLevelSource.class) return "";
        if (server.getWorldGenSettings().options().generateStructures()
                && !chunks.getGeneratorState().possibleStructureSets().isEmpty()) return "";

        var settings = ((FlatLevelSource) generator).settings();
        if (settings.getClass() != FlatLevelGeneratorSettings.class) return "";
        var biome = settings.getBiome();
        var key = biome.getRegisteredNameIfPresent().orElse("");
        if (key.isEmpty() || key.length() > 512) return "";
        var layers = settings.getLayersInfo();
        if (layers.size() > MAX_LAYERS) return "";
        int height = 0;
        for (var layer : layers) {
            if (layer.getClass() != FlatLayerInfo.class || layer.getHeight() <= 0
                    || layer.getHeight() > MAX_HEIGHT - height) return "";
            height += layer.getHeight();
        }
        // adjustGenerationSettings moves non-opaque layers into placed
        // features and mutates its receiver. Never run it on live settings.
        var copy = settings.withBiomeAndLayers(layers, settings.structureOverrides(), biome);
        var generation = copy.adjustGenerationSettings(biome);
        if (!generation.features().isEmpty() || generation.getCarvers().iterator().hasNext()) return "";
        var column = copy.getLayers();
        var configured = settings.getLayers();
        if (column.size() != height || configured.size() != height) return "";
        for (int i = 0; i < height; i++) {
            var state = column.get(i);
            if (state == null || state != configured.get(i) || state.hasBlockEntity()
                    || Block.stateById(Block.getId(state)) != state) return "";
        }

        var air = Blocks.AIR.defaultBlockState();
        for (int i = 0; i < states.length; i++) {
            int index = first - level.getMinY() + i;
            states[i] = Block.getId(index < height ? column.get(index) : air);
        }
        return key;
    }
}
