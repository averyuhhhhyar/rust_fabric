// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import java.lang.reflect.Proxy;
import java.util.concurrent.CompletableFuture;
import net.minecraft.server.level.ChunkLevel;
import net.minecraft.server.level.GenerationChunkHolder;
import net.minecraft.util.StaticCache2D;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.PalettedContainerFactory;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.UpgradeData;
import net.minecraft.world.level.chunk.status.ChunkPyramid;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.chunk.status.ChunkStep;

/** Chunk storage for one FEATURES request, including every dependency.
 * This object and all its chunks are independent of the live level.
 */
final class TerrainGrid {
    static final ChunkStep FEATURES = ChunkPyramid.GENERATION_PYRAMID.getStepTo(ChunkStatus.FEATURES);
    private final ChunkPos center;
    final StaticCache2D<GenerationChunkHolder> holders;

    TerrainGrid(ChunkPos center, LevelHeightAccessor height, PalettedContainerFactory factory) {
        this.center = center;
        int border = FEATURES.getAccumulatedRadiusOf(ChunkStatus.EMPTY);
        if (border > 10 || FEATURES.getAccumulatedRadiusOf(ChunkStatus.TERRAIN) > 1
                || FEATURES.getAccumulatedRadiusOf(ChunkStatus.NOISE_BIOMES) > 2) {
            throw new UnsupportedOperationException("Unexpected generation radii");
        }
        holders = StaticCache2D.create(center.x(), center.z(), border,
            (x, z) -> new Slot(new ProtoChunk(new ChunkPos(x, z), UpgradeData.EMPTY, height, factory, null)));
    }

    ProtoChunk chunk(int x, int z) {
        return ((Slot) holders.get(x, z)).chunk;
    }

    ProtoChunk result() {
        return chunk(center.x(), center.z());
    }

    @FunctionalInterface
    interface Visitor {
        void run(ProtoChunk chunk) throws Exception;
    }

    void visit(ChunkStatus stage, Visitor visitor) throws Exception {
        int radius = FEATURES.getAccumulatedRadiusOf(stage);
        for (int x = center.x() - radius; x <= center.x() + radius; x++) {
            for (int z = center.z() - radius; z <= center.z() + radius; z++) {
                visitor.run(chunk(x, z));
            }
        }
    }

    // ChunkGenerator.createReferences and StructureManager only need
    // getChunk(x,z[,status]) here. Reject any attempt to open storage,
    // query live blocks or access the server through the worker view.
    WorldGenLevel structureView() {
        return (WorldGenLevel) Proxy.newProxyInstance(WorldGenLevel.class.getClassLoader(),
            new Class<?>[] {WorldGenLevel.class}, (proxy, method, args) -> {
                if (method.getName().equals("getChunk") && (args.length == 2 || args.length == 3)
                        && args[0] instanceof Integer x && args[1] instanceof Integer z) {
                    var chunk = chunk(x, z);
                    if (args.length == 2 || args[2] instanceof ChunkStatus status
                            && chunk.getPersistedStatus().isOrAfter(status)) return chunk;
                }
                throw new UnsupportedOperationException("Detached structure access: " + method.getName());
            });
    }

    // Only the read interface is used by the game's biome upscaler and
    // WorldGenRegion. These holders never join a ChunkMap or issue tickets.
    private static final class Slot extends GenerationChunkHolder {
        private final ProtoChunk chunk;

        Slot(ProtoChunk chunk) {
            super(chunk.getPos());
            this.chunk = chunk;
        }

        @Override public ChunkAccess getLatestChunk() { return chunk; }
        @Override public ChunkStatus getPersistedStatus() { return chunk.getPersistedStatus(); }
        @Override public ChunkStatus getLatestStatus() { return getPersistedStatus(); }
        @Override public ChunkAccess getChunkIfPresentUnchecked(ChunkStatus status) {
            return getPersistedStatus().isOrAfter(status) ? chunk : null;
        }
        @Override public ChunkAccess getChunkIfPresent(ChunkStatus status) {
            return getChunkIfPresentUnchecked(status);
        }
        @Override public int getTicketLevel() { return ChunkLevel.byStatus(getPersistedStatus()); }
        @Override public int getQueueLevel() { return getTicketLevel(); }
        @Override protected void addSaveDependency(CompletableFuture<?> future) {
            throw new UnsupportedOperationException("Detached generation does not persist chunks");
        }
    }
}
