// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.LinkedHashMap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.RegistryAccess;
import net.minecraft.nbt.NbtIo;
import net.minecraft.util.ProblemReporter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.chunk.status.ChunkStatus;
import net.minecraft.world.level.storage.TagValueOutput;

/** One bulk, owned transfer. Coordinates are x-fastest, then z, then y. */
final class TerrainSnapshot {
    private TerrainSnapshot() {}
    // Matches Rust MAX_TERRAIN_CELLS. State + biome rows occupy at most 3 MiB.
    private static final int MAX_CELLS = 32 * 512 * 32;
    private static final int MAX_TAG = 1 << 20;
    private static final int TAG_BUDGET = 4 << 20;

    static boolean valid(int[] box, int minY, int height) {
        if (box.length < 6 || box.length > 38 || (box.length & 1) != 0 || height < 1 || height > 512) return false;
        int x = box[0], y = box[1], z = box[2], width = box[3], rows = box[4], depth = box[5];
        if (width < 1 || width > 64 || depth < 1 || depth > 64 || rows < 1 || rows > height
                || width * rows * depth > MAX_CELLS || y < minY || y + (long) rows > minY + (long) height
                || x < -30_000_000 || x + (long) width > 30_000_000 || (x & 15) + width > 64
                || z < -30_000_000 || z + (long) depth > 30_000_000 || (z & 15) + depth > 64) {
            return false;
        }
        int lastX = (x + width - 1) >> 4, lastZ = (z + depth - 1) >> 4;
        int firstX = x >> 4, firstZ = z >> 4;
        if (box.length == 6) return firstX == lastX && firstZ == lastZ;
        // A list is the ordered set of requested chunks. Irregular
        // selections can skip any chunk not containing a selected point.
        int seen = 0;
        for (int i = 6; i < box.length; i += 2) {
            int cx = box[i], cz = box[i + 1];
            if (cx < firstX || cx > lastX || cz < firstZ || cz > lastZ) return false;
            int bit = 1 << ((cx - firstX) + (cz - firstZ) * 4);
            if ((seen & bit) != 0) return false;
            seen |= bit;
        }
        return true;
    }

    private static final class TagBuffer extends ByteArrayOutputStream {
        @Override public void write(int b) {
            if (count == MAX_TAG) throw new IllegalArgumentException("Oversized generated tag");
            super.write(b);
        }
        @Override public void write(byte[] bytes, int start, int length) {
            if (length > MAX_TAG - count) throw new IllegalArgumentException("Oversized generated tag");
            super.write(bytes, start, length);
        }
    }

    static byte[] encode(TerrainGrid grid, RegistryAccess registry, int[] box, boolean biomes)
            throws IOException {
        int count = box[3] * box[4] * box[5];
        var payload = new ByteArrayOutputStream(6 + count * (biomes ? 6 : 4));
        var out = new DataOutputStream(payload);
        var palette = new LinkedHashMap<String, Integer>();
        out.writeInt(count);
        var tags = new ByteArrayOutputStream();
        var sparse = new DataOutputStream(tags);
        var buffer = new TagBuffer();
        var tagOut = new DataOutputStream(buffer);
        var at = new BlockPos.MutableBlockPos();

        for (int index = 0; index < count; index++) {
            int x = box[0] + index % box[3], y = box[1] + index / (box[3] * box[5]);
            int z = box[2] + index / box[3] % box[5];
            var chunk = grid.chunk(x >> 4, z >> 4);
            if (!chunk.getPersistedStatus().isOrAfter(ChunkStatus.FEATURES)) {
                // Outside the region. Rust verified complete coverage of
                // active cells and clears these slots after decoding.
                out.writeInt(0);
                if (biomes) out.writeShort(0);
                continue;
            }
            at.set(x, y, z);
            var state = chunk.getBlockState(at);
            int id = Block.getId(state);
            if (id < 0 || Block.stateById(id) != state) throw new IOException("Unknown terrain state");
            out.writeInt(id);
            if (biomes) {
                var name = chunk.getBiome(x, y, z).getRegisteredNameIfPresent().orElseThrow();
                int slot = palette.computeIfAbsent(name, ignored -> palette.size());
                if (slot >= 256 || name.length() > 512) throw new IOException("Oversized terrain palette");
                out.writeShort(slot);
            }
            if (!state.hasBlockEntity()) continue;
            // Do not promote a pending protochunk tag to a live entity.
            // CoreMcWorld only copies entities already materialized here.
            var entity = chunk.getBlockEntity(at);
            if (entity == null) continue;
            var data = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, registry);
            entity.saveWithId(data);
            buffer.reset();
            NbtIo.write(data.buildResult(), tagOut);
            if (tags.size() > TAG_BUDGET - buffer.size() - 8) throw new IOException("Terrain tags too large");
            sparse.writeInt(index);
            sparse.writeInt(buffer.size());
            buffer.writeTo(sparse);
        }

        out.writeShort(palette.size());
        for (var key : palette.keySet()) out.writeUTF(key);
        tags.writeTo(out);
        return payload.toByteArray();
    }
}
