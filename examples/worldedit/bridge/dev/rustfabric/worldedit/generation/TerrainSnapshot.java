// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import java.io.IOException;
import java.util.LinkedHashMap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.core.RegistryAccess;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.util.ProblemReporter;
import net.minecraft.world.level.biome.Biome;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.storage.TagValueOutput;

/** One bulk, owned transfer. Coordinates are x-fastest, then z, then y. */
final class TerrainSnapshot {
    private TerrainSnapshot() {}
    // Matches Rust MAX_TERRAIN_CELLS. State + biome rows occupy at most 3 MiB.
    static final int MAX_CELLS = 32 * 512 * 32;

    static boolean allowed(int width, int depth) {
        return width >= 1 && width <= 16 && depth >= 1 && depth <= 16 && width * depth <= 16;
    }

    static boolean validBounds(int[] box, int minY, int height) {
        if (box.length < 6 || box.length > 38 || (box.length & 1) != 0 || height < 1 || height > 512) return false;
        int x = box[0], y = box[1], z = box[2], width = box[3], rows = box[4], depth = box[5];
        if (width < 1 || width > 256 || depth < 1 || depth > 256 || rows < 1 || rows > height
                || width * rows * depth > MAX_CELLS || y < minY || y + (long) rows > minY + (long) height
                || x < -30_000_000 || x + (long) width > 30_000_000
                || z < -30_000_000 || z + (long) depth > 30_000_000) {
            return false;
        }
        return allowed(((x + width - 1) >> 4) - (x >> 4) + 1, ((z + depth - 1) >> 4) - (z >> 4) + 1);
    }

    static boolean valid(int[] box, int minY, int height) {
        if (!validBounds(box, minY, height)) return false;
        int firstX = box[0] >> 4, firstZ = box[2] >> 4;
        int lastX = (box[0] + box[3] - 1) >> 4, lastZ = (box[2] + box[5] - 1) >> 4;
        int columns = lastX - firstX + 1;
        if (box.length == 6) return firstX == lastX && firstZ == lastZ;
        // A list is the ordered set of requested chunks. Irregular
        // selections can skip any chunk not containing a selected point.
        int seen = 0;
        for (int i = 6; i < box.length; i += 2) {
            int cx = box[i], cz = box[i + 1];
            if (cx < firstX || cx > lastX || cz < firstZ || cz > lastZ) return false;
            int bit = 1 << ((cx - firstX) + (cz - firstZ) * columns);
            if ((seen & bit) != 0) return false;
            seen |= bit;
        }
        return true;
    }

    static byte[] encode(TerrainGrid grid, RegistryAccess registry, int[] box, boolean biomes)
            throws IOException {
        int count = box[3] * box[4] * box[5];
        var payload = new GenerationPayload(6 + count * (biomes ? 6 : 4));
        var out = payload.rows();
        var palette = new LinkedHashMap<String, Integer>();
        out.writeInt(count);
        visit(grid, registry, box, biomes, (index, state, biome, tag) -> {
            if (state == null) {
                out.writeInt(0);
                if (biomes) out.writeShort(0);
                return;
            }
            int id = Block.getId(state);
            if (id < 0 || Block.stateById(id) != state) throw new IOException("Unknown terrain state");
            out.writeInt(id);
            if (biomes) {
                var name = biome.getRegisteredNameIfPresent().orElseThrow();
                int slot = palette.computeIfAbsent(name, ignored -> palette.size());
                if (slot >= 256 || name.length() > 512) throw new IOException("Oversized terrain palette");
                out.writeShort(slot);
            }
            if (tag != null) payload.entity(index, tag);
        });
        out.writeShort(palette.size());
        for (var key : palette.keySet()) out.writeUTF(key);
        return payload.finish();
    }

    @FunctionalInterface
    interface Row {
        void accept(int index, BlockState state, Holder<Biome> biome, CompoundTag tag) throws IOException;
    }

    /** One encounter order for both the Rust transfer and typed extent replay. */
    static void visit(TerrainGrid grid, RegistryAccess registry, int[] box, boolean biomes, Row row)
            throws IOException {
        int count = box[3] * box[4] * box[5];
        var at = new BlockPos.MutableBlockPos();

        for (int index = 0; index < count; index++) {
            int x = box[0] + index % box[3], y = box[1] + index / (box[3] * box[5]);
            int z = box[2] + index / box[3] % box[5];
            var chunk = grid.captured(x >> 4, z >> 4);
            if (chunk == null || !chunk.getPersistedStatus().isOrAfter(ChunkStatus.FEATURES)) {
                // Outside the region. Rust verified complete coverage of
                // active cells and clears these slots after decoding.
                row.accept(index, null, null, null);
                continue;
            }
            at.set(x, y, z);
            var state = chunk.getBlockState(at);
            var biome = biomes ? chunk.getBiome(x, y, z) : null;
            row.accept(index, state, biome, generatedTag(chunk, at, state, registry));
        }
    }

    // Preserve pending tags. Like CoreMcWorld, export only an entity that
    // the generator already materialized at this exact position.
    static CompoundTag generatedTag(ProtoChunk chunk, BlockPos at, BlockState state, RegistryAccess registry) {
        if (!state.hasBlockEntity()) return null;
        var entity = chunk.getBlockEntity(at);
        if (entity == null) return null;
        var data = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, registry);
        entity.saveWithId(data);
        return data.buildResult();
    }
}
