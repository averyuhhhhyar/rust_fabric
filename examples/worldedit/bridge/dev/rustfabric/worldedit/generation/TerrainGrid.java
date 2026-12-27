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

/** Chunk storage for ordered FEATURES requests, including every dependency.
 * This object and all its chunks are independent of the live level.
 */
final class TerrainGrid {
    static final ChunkStep FEATURES = ChunkPyramid.GENERATION_PYRAMID.getStepTo(ChunkStatus.FEATURES);
    private int remaining = 1 << 20;
    // Only allocate the dependency rectangle. Vanilla's per-request square
    // views share these exact holders, including all existing decorations.
    private final Layout layout;
    private final Slot[] slots;

    record Layout(int x0, int z0, int width, int depth, int border) {
        static Layout forBox(int[] box, int border) {
            int x = box[0] >> 4, z = box[2] >> 4;
            int width = ((box[0] + box[3] - 1) >> 4) - x + 1;
            int depth = ((box[2] + box[5] - 1) >> 4) - z + 1;
            // width * depth <= 16 and width + depth <= 10. Even with
            // padding this fits the old (2 * border + 5)^2 storage bound.
            if (border < 0 || border > 10 || !TerrainSnapshot.allowed(width, depth)) {
                throw new IllegalArgumentException("Detached generation bounds");
            }
            return new Layout(x - border, z - border, width + 2 * border, depth + 2 * border, border);
        }

        int index(int x, int z) {
            int dx = x - x0;
            int dz = z - z0;
            // Check both axes. A Z overflow must not alias the next column.
            if (dx < 0 || dz < 0 || dx >= width || dz >= depth) {
                throw new IllegalArgumentException("Outside detached generation bounds");
            }
            return dx * depth + dz;
        }

        <T> StaticCache2D<T> window(int x, int z, T[] cells) {
            return StaticCache2D.create(x, z, border, (cx, cz) -> cells[index(cx, cz)]);
        }
    }

    TerrainGrid(int[] box, LevelHeightAccessor height, PalettedContainerFactory factory) {
        if (FEATURES.getAccumulatedRadiusOf(ChunkStatus.TERRAIN) > 1
                || FEATURES.getAccumulatedRadiusOf(ChunkStatus.NOISE_BIOMES) > 2) {
            throw new UnsupportedOperationException("Unexpected generation radii");
        }
        layout = Layout.forBox(box, FEATURES.getAccumulatedRadiusOf(ChunkStatus.EMPTY));
        slots = new Slot[layout.width() * layout.depth()];
        for (int x = layout.x0(); x < layout.x0() + layout.width(); x++) {
            for (int z = layout.z0(); z < layout.z0() + layout.depth(); z++) {
                var chunk = new ProtoChunk(new ChunkPos(x, z), UpgradeData.EMPTY, height, factory, null);
                slots[layout.index(x, z)] = new Slot(chunk);
            }
        }
    }

    StaticCache2D<GenerationChunkHolder> window(ChunkPos center) {
        return layout.window(center.x(), center.z(), slots);
    }

    ProtoChunk chunk(int x, int z) {
        return slots[layout.index(x, z)].chunk;
    }


    // Decoration runs only on the invoking server thread. The write
    // budget and deadline apply to all features across all target chunks.
    void checkWrite(long deadline) {
        if (--remaining < 0 || (remaining % 1024 == 0 && deadline - System.nanoTime() <= 0)) {
            throw new UnsupportedOperationException("Decoration budget exhausted");
        }
    }

    @FunctionalInterface
    interface Visitor {
        void run(ProtoChunk chunk) throws Exception;
    }

    void visit(ChunkPos center, ChunkStatus stage, Visitor visitor) throws Exception {
        int radius = FEATURES.getAccumulatedRadiusOf(stage);
        for (int x = center.x() - radius; x <= center.x() + radius; x++) {
            for (int z = center.z() - radius; z <= center.z() + radius; z++) {
                var next = chunk(x, z);
                if (!next.getPersistedStatus().isOrAfter(stage)) visitor.run(next);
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
