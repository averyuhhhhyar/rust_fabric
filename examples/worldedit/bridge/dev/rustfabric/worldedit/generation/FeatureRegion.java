// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import net.minecraft.core.BlockPos;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.GenerationChunkHolder;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.WorldGenRegion;
import net.minecraft.util.StaticCache2D;
import net.minecraft.world.DifficultyInstance;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.border.WorldBorder;
import net.minecraft.world.level.chunk.ChunkSource;
import net.minecraft.world.level.chunk.LightChunk;
import net.minecraft.world.level.chunk.LightChunkGetter;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.lighting.LevelLightEngine;
import net.minecraft.world.level.storage.LevelData;

/**
 * Owner-thread decoration over detached protochunks. The inherited region
 * supplies the game's biome, heightmap, feature random, tick and read logic.
 * Do not let a decorator acquire the source level or a mutable subsystem.
 */
final class FeatureRegion extends WorldGenRegion {
    private final long deadline;
    private final long gameTime;
    private final TerrainGrid grid;
    private LevelLightEngine light;

    FeatureRegion(ServerLevel source, TerrainGrid grid, StaticCache2D<GenerationChunkHolder> window,
                  ProtoChunk center, long deadline) {
        super(source, window, TerrainGrid.FEATURES, center);
        this.grid = grid;
        this.deadline = deadline;
        this.gameTime = source.getGameTime();
    }

    private static UnsupportedOperationException unavailable() {
        return new UnsupportedOperationException("Feature requires live access");
    }

    @Deprecated
    @Override public ServerLevel getLevel() { throw unavailable(); }
    @Override public MinecraftServer getServer() { throw unavailable(); }
    // LevelAccessor.createTick needs only the clock. WorldGenRegion routes
    // scheduled block and fluid ticks to the detached protochunks.
    @Override public long getGameTime() { return gameTime; }
    @Override public LevelData getLevelData() { throw unavailable(); }
    @Override public ChunkSource getChunkSource() { throw unavailable(); }
    @Override public WorldBorder getWorldBorder() { throw unavailable(); }
    @Override public LevelLightEngine getLightEngine() { throw unavailable(); }
    @Override public DifficultyInstance getCurrentDifficultyAt(BlockPos pos) { throw unavailable(); }
    @Override public boolean addFreshEntity(Entity entity) { throw unavailable(); }
    @Override public boolean isOldChunkAround(ChunkPos pos, int range) { return false; }

    // Snow and freeze decorators query brightness before INITIALIZE_LIGHT.
    // Use the vanilla empty layer values for this dimension. Never use or
    // expose the server's light engine, even for a read of the same position.
    private record Unlit(BlockGetter getLevel) implements LightChunkGetter {
        @Override public LightChunk getChunkForLighting(int x, int z) { return null; }
    }

    private LevelLightEngine lighting() {
        if (light == null) {
            var center = getCenter();
            var source = new Unlit(grid.chunk(center.x(), center.z()));
            light = new LevelLightEngine(source, true, dimensionType().hasSkyLight());
        }
        return light;
    }

    @Override public int getBrightness(LightLayer layer, BlockPos pos) {
        return lighting().getLayerListener(layer).getLightValue(pos);
    }

    @Override public int getRawBrightness(BlockPos pos, int darkening) {
        return lighting().getRawBrightness(pos, darkening);
    }

    @Override
    public boolean setBlock(BlockPos pos, BlockState next, int flags, int recursionLeft) {
        // WorldGenRegion.setBlock forwards POI changes to its ServerLevel,
        // so use only the protochunk write and pending tag here. POI and
        // neighbor updates belong to the final real-world edit.
        grid.checkWrite(deadline);
        if (!ensureCanWrite(pos)) return false;
        var chunk = getChunk(pos);
        var old = chunk.setBlockState(pos, next, flags);
        if (next.hasBlockEntity()) {
            var pending = new CompoundTag();
            pending.putString("id", "DUMMY");
            pending.putInt("x", pos.getX());
            pending.putInt("y", pos.getY());
            pending.putInt("z", pos.getZ());
            chunk.setBlockEntityNbt(pending);
        } else if (old != null && old.hasBlockEntity()) {
            chunk.removeBlockEntity(pos);
        }
        // No queued post-processing occurs before FEATURES is captured.
        return true;
    }
}
