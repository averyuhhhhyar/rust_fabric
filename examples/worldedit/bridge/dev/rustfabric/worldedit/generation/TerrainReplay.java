// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.coremc.CoreMcAdapter;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import dev.rustfabric.worldedit.FlatTerrain;
import dev.rustfabric.worldedit.TerrainRows;
import dev.rustfabric.worldedit.TransferTags;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Objects;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.level.block.Block;

/** Regenerate into a plugin's extent, without a second world or any direct world writes. */
public final class TerrainReplay {
    private TerrainReplay() {}

    private record Image(BaseBlock[] blocks, BiomeType[] biomes, int stride) {}

    public static void apply(ServerLevel level, CoreMcAdapter adapter, Region region, Extent extent, boolean biomes)
            throws WorldEditException {
        Objects.requireNonNull(extent);
        requireActive(level);
        int[] box = request(level, region);
        var points = new ArrayList<BlockVector3>();
        for (var point : region) {
            if (points.size() == TerrainSnapshot.MAX_CELLS) {
                throw new IllegalArgumentException("Too many regeneration visits");
            }
            points.add(point);
        }
        int[] order = new int[3 * points.size()];
        for (int i = 0; i < points.size(); i++) {
            var point = points.get(i);
            order[3 * i] = point.x();
            order[3 * i + 1] = point.y();
            order[3 * i + 2] = point.z();
        }
        if (TerrainRows.indexes(box, order) != points.size()) {
            throw new IllegalArgumentException("Region iterator not covered by requested chunks");
        }
        requireActive(level);
        if (points.isEmpty()) return;

        // Never hold the generator reservation across an extent callback.
        var image = read(level, adapter, box, biomes);
        for (int i = 0; i < points.size(); i++) {
            int row = order[i] / image.stride;
            if (image.blocks[row] == null || (biomes && image.biomes[row] == null)) {
                throw new IllegalStateException("Incomplete generated terrain");
            }
        }
        for (int i = 0; i < points.size(); i++) {
            int row = order[i] / image.stride;
            var point = points.get(i);
            requireActive(level);
            extent.setBlock(point, image.blocks[row]);
            if (biomes) {
                requireActive(level);
                extent.setBiome(point, image.biomes[row]);
            }
        }
    }

    private static int[] request(ServerLevel level, Region region) {
        var min = region.getMinimumPoint();
        var max = region.getMaximumPoint();
        int[] request = new int[6 + 2 * 16];
        request[0] = min.x();
        request[1] = min.y();
        request[2] = min.z();
        request[3] = Math.toIntExact((long) max.x() - min.x() + 1);
        request[4] = Math.toIntExact((long) max.y() - min.y() + 1);
        request[5] = Math.toIntExact((long) max.z() - min.z() + 1);
        if (!TerrainSnapshot.validBounds(request, level.getMinY(), level.getHeight())) {
            throw new IllegalArgumentException("Invalid regeneration bounds");
        }
        int used = 6;
        for (var chunk : region.getChunks()) {
            if (used == request.length) throw new IllegalArgumentException("Too many target chunks");
            request[used++] = chunk.x();
            request[used++] = chunk.z();
        }
        request = Arrays.copyOf(request, used);
        if (!TerrainSnapshot.valid(request, level.getMinY(), level.getHeight())) {
            throw new IllegalArgumentException("Invalid regeneration targets");
        }
        return request;
    }

    private static void requireActive(ServerLevel level) {
        if (!NoiseTerrain.active(level)) throw new IllegalStateException("Inactive source level");
    }

    private static Image read(ServerLevel level, CoreMcAdapter adapter, int[] box, boolean biomes) {
        int[] column = new int[box[4]];
        String biome = FlatTerrain.column(level, box[1], column);
        if (!biome.isEmpty()) {
            var blocks = new BaseBlock[column.length];
            for (int i = 0; i < blocks.length; i++) {
                blocks[i] = adapter.fromNativeBlockState(Block.stateById(column[i])).toBaseBlock();
            }
            var keys = biomes ? new BiomeType[column.length] : null;
            if (biomes) Arrays.fill(keys, Objects.requireNonNull(BiomeType.REGISTRY.get(biome)));
            return new Image(blocks, keys, box[3] * box[5]);
        }
        Image image = NoiseTerrain.capture(level, box, code -> null,
            grid -> capture(level, adapter, grid, box, biomes));
        if (image == null) throw new IllegalStateException("Detached terrain generation failed");
        return image;
    }

    private static Image capture(ServerLevel level, CoreMcAdapter adapter, TerrainGrid grid, int[] box, boolean biomes)
            throws IOException {
        var blocks = new BaseBlock[box[3] * box[4] * box[5]];
        var keys = biomes ? new BiomeType[blocks.length] : null;
        var sparse = new GenerationPayload(0);
        TerrainSnapshot.visit(grid, level.registryAccess(), box, biomes, (index, state, biome, tag) -> {
            if (state == null) return;
            blocks[index] = adapter.fromNativeBlockState(state).toBaseBlock();
            if (biomes) keys[index] = adapter.fromNativeBiome(biome.value());
            if (tag != null) sparse.entity(index, tag);
        });
        // Use the transfer's limits and NBT decoder even when no native byte
        // transfer is needed. A bad tag must fail before the first write.
        byte[] bytes = sparse.finish();
        if (bytes.length != 0) {
            var tags = new TransferTags(bytes);
            for (int i = 0; i < blocks.length; i++) {
                if (blocks[i] != null) blocks[i] = tags.block(i, blocks[i].toImmutableState());
            }
            tags.finish();
        }
        return new Image(blocks, keys, 1);
    }
}
