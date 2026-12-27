package net.minecraft.client.multiplayer;

import java.util.Arrays;
import net.minecraft.core.SectionPos;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.DataLayer;
import net.minecraft.world.level.chunk.LevelChunkSection;
import net.minecraft.world.level.chunk.status.ChunkStatus;

/** Deterministic section data centered on (-3, -2, -7). No chunk creation on a miss. */
public record ClientChunkCache(ClientLevel level) {
    private static int slot(int x, int y, int z) {
        return (x + 4) + 3 * (z + 8) + 9 * (y + 3);
    }

    public Chunk getChunk(int x, int z, ChunkStatus status, boolean create) {
        if (create || status != ChunkStatus.FULL) throw new AssertionError("Unexpected chunk request");
        level.beforeRead.run();
        return x == -2 && z == -6 ? null : new Chunk(x, z, level.getMinSectionY());
    }

    public record Chunk(int x, int z, int low) {
        public LevelChunkSection getSection(int index) {
            int s = slot(x, index + low, z);
            if (s == 12) return new LevelChunkSection(new BlockState(0));
            var cells = new BlockState[4096];
            Arrays.setAll(cells, i -> new BlockState(1 + 4096 * s + i));
            return new LevelChunkSection(cells);
        }
    }

    public ClientChunkCache getLightEngine() { return this; }
    public Layer getLayerListener(LightLayer kind) {
        if (kind == LightLayer.SKY && !level.hasSkyLight()) throw new AssertionError("Unexpected sky");
        return new Layer(kind == LightLayer.SKY);
    }

    public record Layer(boolean sky) {
        public DataLayer getDataLayerData(SectionPos pos) {
            int s = slot(pos.x(), pos.y(), pos.z());
            if (s == 11) return null;
            if (s != 13) return new DataLayer((s + (sky ? 5 : 0)) & 15);
            var data = new byte[2048];
            Arrays.fill(data, (byte) (sky ? 0x23 : 0x41));
            data[2047] = (byte) (sky ? 0x67 : 0x89);
            return new DataLayer(data);
        }
    }
}
