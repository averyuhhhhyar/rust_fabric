// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import dev.rustfabric.worldedit.FlatTerrain;
import it.unimi.dsi.fastutil.objects.ObjectOpenHashSet;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.IntFunction;
import net.minecraft.SharedConstants;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.util.datafix.DataFixers;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.StructureManager;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.status.ChunkPyramid;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.chunk.status.ChunkStatusTasks;
import net.minecraft.world.level.chunk.status.WorldGenContext;
import net.minecraft.world.level.levelgen.FlatLevelSource;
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

    static boolean active(ServerLevel level) {
        var server = level.getServer();
        return server.isSameThread() && server.isRunning() && !server.isStopped()
            && server.getLevel(level.dimension()) == level;
    }

    public static byte[] generate(ServerLevel level, int[] box, boolean biomes) {
        return capture(level, box, code -> new byte[] {(byte) code},
            grid -> TerrainSnapshot.encode(grid, level.registryAccess(), box, biomes));
    }

    @FunctionalInterface
    interface Snapshot<T> {
        T read(TerrainGrid grid) throws java.io.IOException;
    }

    /** Finish reading the detached grid before releasing its reservation. */
    static <T> T capture(ServerLevel level, int[] box, IntFunction<T> failed, Snapshot<T> snapshot) {
        if (!active(level)) return failed.apply(1);
        var generator = level.getChunkSource().getGenerator();
        if (!(generator instanceof NoiseBasedChunkGenerator)
                && !(generator instanceof FlatLevelSource flat && FlatTerrain.supported(flat))) {
            return failed.apply(2);
        }
        if (!TerrainSnapshot.valid(box, level.getMinY(), level.getHeight())) return failed.apply(3);
        long deadline = System.nanoTime() + BUDGET;
        try (var batch = TerrainBatch.acquire(() -> active(level), BUDGET)) {
            if (batch == null) return failed.apply(4);
            var grid = build(level, generator, box, batch, deadline);
            if (grid == null) return failed.apply(7);
            batch.checkpoint();
            T result = snapshot.read(grid);
            batch.checkpoint();
            return result;
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            return failed.apply(5);
        } catch (TimeoutException timeout) {
            return failed.apply(5);
        } catch (Exception failure) {
            if (failure instanceof ExecutionException && failure.getCause() instanceof Error error) throw error;
            LOG.log(System.Logger.Level.WARNING, "Discarded detached generation", failure);
            return failed.apply(6);
        }
    }

    private static TerrainGrid build(ServerLevel level, ChunkGenerator generator,
                                     int[] box, TerrainBatch batch, long deadline) throws Exception {
        var height = LevelHeightAccessor.create(level.getMinY(), level.getHeight());
        var factory = level.palettedContainerFactory();
        var grid = TerrainGrid.create(box, height, factory);
        if (grid == null) return null;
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

        // ServerChunkCache.getChunkFuture blocks the main thread until
        // each request completes. Use the ordered Region.getChunks set
        // from Rust and preserve neighbor writes between requests.
        int targets = box.length == 6 ? 1 : (box.length - 6) / 2;
        for (int i = 0; i < targets; i++) {
            batch.checkpoint();
            var center = box.length == 6 ? new ChunkPos(box[0] >> 4, box[2] >> 4)
                : new ChunkPos(box[6 + 2 * i], box[7 + 2 * i]);
            grid.prepare(i + 1);
            if (!center.isValid()) throw new IllegalArgumentException("Invalid terrain target");
            // The game's structure calculations operate on registry data,
            // templates and private chunks. In particular do not call
            // ServerLevel.onStructureStartsAvailable on these detached starts.
            if (options.generateStructures() && !SharedConstants.DEBUG_DISABLE_STRUCTURES) {
                grid.visit(center, ChunkStatus.STRUCTURE_STARTS, chunk -> batch.submit(() ->
                    generator.createStructures(registry, structureState, manager, chunk, templates, dimension)));
                batch.await();
            }
            grid.visit(center, ChunkStatus.STRUCTURE_STARTS, chunk -> chunk.setPersistedStatus(ChunkStatus.STRUCTURE_STARTS));
            grid.visit(center, ChunkStatus.STRUCTURE_REFERENCES, chunk -> {
                batch.checkpoint();
                generator.createReferences(view, manager, chunk);
                chunk.setPersistedStatus(ChunkStatus.STRUCTURE_REFERENCES);
            });

            // No chunk has a blending history in a fresh world. A live
            // Blender.of(region) would read the original world's chunk map.
            var blender = Blender.empty();
            grid.visit(center, ChunkStatus.NOISE_BIOMES, chunk -> batch.submit(() ->
                generator.createNoiseBiomes(random, blender, chunk, factory)));
            batch.await();
            grid.visit(center, ChunkStatus.NOISE_BIOMES, chunk -> chunk.setPersistedStatus(ChunkStatus.NOISE_BIOMES));

            // 26.4.1 consumes this context synchronously to look up the
            // generator and its RandomState. The worker receives only the
            // resolver built from detached noise biomes and its protochunk.
            var context = new WorldGenContext(level, generator, templates, source.getLightEngine(),
                task -> { throw new UnsupportedOperationException("Unexpected main-thread callback"); },
                pos -> { throw new UnsupportedOperationException("Unexpected save request"); });
            var window = grid.window(center);
            grid.visit(center, ChunkStatus.BIOMES, chunk -> batch.submit(() ->
                ChunkStatusTasks.upscaleBiomes(context, ChunkPyramid.GENERATION_PYRAMID.getStepTo(ChunkStatus.BIOMES),
                    window, chunk)));
            batch.await();
            grid.visit(center, ChunkStatus.BIOMES, chunk -> chunk.setPersistedStatus(ChunkStatus.BIOMES));

            // A null region selects the vanilla uncached carver-biome
            // resolver. FlatLevelSource.buildTerrain ignores that argument.
            grid.visit(center, ChunkStatus.TERRAIN, chunk -> batch.submit(() ->
                generator.buildTerrain(chunk, blender, random, manager, null,
                    chunk.collectBiomesInPalette(new ObjectOpenHashSet<>()))));
            batch.await();
            grid.visit(center, ChunkStatus.TERRAIN, NoiseTerrain::finishTerrain);

            // Decoration can observe its neighbors. Run it on the owner
            // thread and only for the requested chunk, not the dependencies.
            var target = grid.chunk(center.x(), center.z());
            target.setNoiseBiomeChunk(null);
            if (!SharedConstants.DEBUG_DISABLE_FEATURES) {
                batch.checkpoint();
                var region = new FeatureRegion(level, grid, window, target, deadline);
                generator.applyBiomeDecoration(region, target, manager);
            }
            target.setPersistedStatus(ChunkStatus.FEATURES);
        }
        return grid;
    }

    private static void finishTerrain(ProtoChunk chunk) {
        Heightmap.primeHeightmaps(chunk, ChunkStatus.FINAL_HEIGHTMAPS);
        Heightmap.copyHeightmap(chunk, Heightmap.Types.WORLD_SURFACE, Heightmap.Types.WORLD_SURFACE_WG);
        Heightmap.copyHeightmap(chunk, Heightmap.Types.OCEAN_FLOOR, Heightmap.Types.OCEAN_FLOOR_WG);
        chunk.setPersistedStatus(ChunkStatus.TERRAIN);
    }
}
