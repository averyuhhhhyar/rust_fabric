// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import it.unimi.dsi.fastutil.objects.ObjectOpenHashSet;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import net.minecraft.SharedConstants;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.util.datafix.DataFixers;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.StructureManager;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.status.ChunkPyramid;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.chunk.status.ChunkStatusTasks;
import net.minecraft.world.level.chunk.status.WorldGenContext;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.levelgen.NoiseBasedChunkGenerator;
import net.minecraft.world.level.levelgen.blending.Blender;
import net.minecraft.world.level.levelgen.structure.StructureCheck;

/**
 * Ask the pinned vanilla generator for the same FEATURES status as
 * CoreMcWorld.regenerate. Only new protochunks are visible to the generator.
 * Never construct a second level or open chunk storage.
 */
public final class NoiseTerrain {
    private NoiseTerrain() {}

    private static final long BUDGET = TimeUnit.SECONDS.toNanos(12);
    private static final System.Logger LOG = System.getLogger(NoiseTerrain.class.getName());

    private static boolean active(ServerLevel level) {
        var server = level.getServer();
        return server.isSameThread() && server.isRunning() && !server.isStopped()
            && server.getLevel(level.dimension()) == level;
    }

    public static byte[] generate(ServerLevel level, int[] box, boolean biomes) {
        if (!active(level)) return new byte[] {1};
        if (!(level.getChunkSource().getGenerator() instanceof NoiseBasedChunkGenerator generator)) {
            return new byte[] {2};
        }
        if (!TerrainSnapshot.valid(box, level.getMinY(), level.getHeight())) return new byte[] {3};
        var center = new ChunkPos(box[0] >> 4, box[2] >> 4);
        if (!center.isValid()) return new byte[] {3};
        long deadline = System.nanoTime() + BUDGET;
        try (var batch = TerrainBatch.acquire(() -> active(level), BUDGET)) {
            if (batch == null) return new byte[] {4};
            var grid = build(level, generator, center, batch, deadline);
            batch.checkpoint();
            byte[] result = TerrainSnapshot.encode(grid.result(), level.registryAccess(), box, biomes);
            batch.checkpoint();
            return result;
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            return new byte[] {5};
        } catch (TimeoutException timeout) {
            return new byte[] {5};
        } catch (Exception failure) {
            if (failure instanceof ExecutionException && failure.getCause() instanceof Error error) throw error;
            LOG.log(System.Logger.Level.WARNING, "Discarded detached generation", failure);
            return new byte[] {6};
        }
    }

    private static TerrainGrid build(ServerLevel level, NoiseBasedChunkGenerator generator,
                                     ChunkPos center, TerrainBatch batch, long deadline) throws Exception {
        var height = LevelHeightAccessor.create(level.getMinY(), level.getHeight());
        var factory = level.palettedContainerFactory();
        var grid = new TerrainGrid(center, height, factory);
        var source = level.getChunkSource();
        var random = source.randomState();
        var structureState = source.getGeneratorState();
        var templates = level.getStructureTemplateManager();
        var options = level.getServer().getWorldGenSettings().options();
        var registry = level.registryAccess();
        var dimension = level.dimension();
        var view = grid.structureView();
        var index = new StructureCheck((pos, visitor) -> {
            throw new UnsupportedOperationException("Detached generation cannot scan saved chunks");
        }, registry, templates, dimension, generator, random, height,
            generator.getBiomeSource(), level.getSeed(), DataFixers.getDataFixer());
        var manager = new StructureManager(view, options, index);

        // The game's structure calculations operate on registry data,
        // templates and private chunks. In particular do not call
        // ServerLevel.onStructureStartsAvailable on these detached starts.
        if (options.generateStructures() && !SharedConstants.DEBUG_DISABLE_STRUCTURES) {
            grid.visit(ChunkStatus.STRUCTURE_STARTS, chunk -> batch.submit(() ->
                generator.createStructures(registry, structureState, manager, chunk, templates, dimension)));
            batch.await();
        }
        grid.visit(ChunkStatus.STRUCTURE_STARTS, chunk -> chunk.setPersistedStatus(ChunkStatus.STRUCTURE_STARTS));
        grid.visit(ChunkStatus.STRUCTURE_REFERENCES, chunk -> {
            batch.checkpoint();
            generator.createReferences(view, manager, chunk);
            chunk.setPersistedStatus(ChunkStatus.STRUCTURE_REFERENCES);
        });

        // No chunk has a blending history in a fresh world. A live
        // Blender.of(region) would read the original world's chunk map.
        var blender = Blender.empty();
        grid.visit(ChunkStatus.NOISE_BIOMES, chunk -> batch.submit(() ->
            generator.createNoiseBiomes(random, blender, chunk, factory)));
        batch.await();
        grid.visit(ChunkStatus.NOISE_BIOMES, chunk -> chunk.setPersistedStatus(ChunkStatus.NOISE_BIOMES));

        // 26.4.1 consumes this context synchronously to look up the
        // generator and its RandomState. The worker receives only the
        // resolver built from detached noise biomes and its protochunk.
        var context = new WorldGenContext(level, generator, templates, source.getLightEngine(),
            task -> { throw new UnsupportedOperationException("Unexpected main-thread callback"); },
            pos -> { throw new UnsupportedOperationException("Unexpected save request"); });
        grid.visit(ChunkStatus.BIOMES, chunk -> batch.submit(() ->
            ChunkStatusTasks.upscaleBiomes(context, ChunkPyramid.GENERATION_PYRAMID.getStepTo(ChunkStatus.BIOMES),
                grid.holders, chunk)));
        batch.await();
        grid.visit(ChunkStatus.BIOMES, chunk -> chunk.setPersistedStatus(ChunkStatus.BIOMES));

        // A null region selects the vanilla uncached carver-biome
        // resolver, avoiding any level reference on a terrain worker.
        grid.visit(ChunkStatus.TERRAIN, chunk -> batch.submit(() ->
            generator.buildTerrain(chunk, blender, random, manager, null,
                chunk.collectBiomesInPalette(new ObjectOpenHashSet<>()))));
        batch.await();
        grid.visit(ChunkStatus.TERRAIN, NoiseTerrain::finishTerrain);

        // Decoration can observe its neighbors. Run it on the owner
        // thread and only for the requested chunk, not the dependencies.
        var target = grid.result();
        target.setNoiseBiomeChunk(null);
        if (!SharedConstants.DEBUG_DISABLE_FEATURES) {
            batch.checkpoint();
            var region = new FeatureRegion(level, grid, deadline);
            generator.applyBiomeDecoration(region, target, manager);
        }
        target.setPersistedStatus(ChunkStatus.FEATURES);
        return grid;
    }

    private static void finishTerrain(ProtoChunk chunk) {
        Heightmap.primeHeightmaps(chunk, ChunkStatus.FINAL_HEIGHTMAPS);
        Heightmap.copyHeightmap(chunk, Heightmap.Types.WORLD_SURFACE, Heightmap.Types.WORLD_SURFACE_WG);
        Heightmap.copyHeightmap(chunk, Heightmap.Types.OCEAN_FLOOR, Heightmap.Types.OCEAN_FLOOR_WG);
        chunk.setPersistedStatus(ChunkStatus.TERRAIN);
    }
}
