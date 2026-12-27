// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.util.List;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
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

    private record Column(String key, List<BlockState> layers, boolean needsChunks) {}

    /** Only the unmodified vanilla flat generator with checked layers. */
    public static boolean supported(FlatLevelSource generator) {
        return inspect(generator) != null;
    }

    private static Column inspect(FlatLevelSource generator) {
        if (generator.getClass() != FlatLevelSource.class) return null;
        var settings = generator.settings();
        if (settings.getClass() != FlatLevelGeneratorSettings.class) return null;
        var biome = settings.getBiome();
        var key = biome.getRegisteredNameIfPresent().orElse("");
        if (key.isEmpty() || key.length() > 512) return null;
        var layers = settings.getLayersInfo();
        if (layers.size() > MAX_LAYERS) return null;
        int height = 0;
        boolean hasTiles = false;
        for (var layer : layers) {
            if (layer.getClass() != FlatLayerInfo.class || layer.getHeight() <= 0
                    || layer.getHeight() > MAX_HEIGHT - height) return null;
            var state = layer.getBlockState();
            if (state == null || Block.stateById(Block.getId(state)) != state) return null;
            if (state.hasBlockEntity()) {
                // Flat presets describe default block states only. Never
                // synthesize an inventory or consult the original chunk.
                var id = BuiltInRegistries.BLOCK.getKey(state.getBlock());
                if (id == null || !"minecraft".equals(id.getNamespace())
                        || state != state.getBlock().defaultBlockState()) return null;
                hasTiles = true;
            }
            height += layer.getHeight();
        }
        // adjustGenerationSettings moves non-opaque layers into placed
        // features and mutates its receiver. Never run it on live settings.
        var copy = settings.withBiomeAndLayers(layers, settings.structureOverrides(), biome);
        var generation = copy.adjustGenerationSettings(biome);
        boolean decorated = !generation.features().isEmpty() || generation.getCarvers().iterator().hasNext();
        var column = copy.getLayers();
        var configured = settings.getLayers();
        if (column.size() != height || configured.size() != height) return null;
        for (int i = 0; i < height; i++) {
            // The generator moves non-opaque layers into feature
            // placements, represented by null here. They must run
            // through FEATURES and never through the uniform fill.
            if (column.get(i) != configured.get(i)) return null;
            decorated |= column.get(i) == null;
        }
        return new Column(key, column, decorated || hasTiles);
    }

    /** Return an empty identifier when exact regeneration cannot be proven. */
    public static String column(ServerLevel level, int first, int[] states) {
        var server = level.getServer();
        if (!server.isSameThread() || !server.isRunning() || server.isStopped()
                || server.getLevel(level.dimension()) != level) return "";
        if (states.length == 0 || states.length > MAX_HEIGHT || first < level.getMinY()
                || (long) first + states.length - 1 > level.getMaxY()) return "";

        var chunks = level.getChunkSource();
        var generator = chunks.getGenerator();
        if (!(generator instanceof FlatLevelSource flat)) return "";
        if (server.getWorldGenSettings().options().generateStructures()
                && !chunks.getGeneratorState().possibleStructureSets().isEmpty()) return "";

        var profile = inspect(flat);
        if (profile == null || profile.needsChunks()) return "";
        var column = profile.layers();
        int height = column.size();
        var air = Blocks.AIR.defaultBlockState();
        for (int i = 0; i < states.length; i++) {
            int index = first - level.getMinY() + i;
            states[i] = Block.getId(index < height ? column.get(index) : air);
        }
        return profile.key();
    }
}
