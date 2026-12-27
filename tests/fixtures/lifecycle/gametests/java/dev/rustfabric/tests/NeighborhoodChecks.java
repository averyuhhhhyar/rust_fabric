package dev.rustfabric.tests;

import dev.tests.LightProbe;
import dev.tests.rustfabric_1lifecycle.SectionNeighborhood;
import java.lang.foreign.MemorySegment;
import java.util.function.Consumer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.SectionPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.chunk.LevelChunkSection;
import net.minecraft.world.level.chunk.status.ChunkStatus;

/** Compare the complete Rust capture to point reads. Never request a chunk load. */
final class NeighborhoodChecks implements Consumer<MemorySegment> {
    private int hash = 1;
    private int deliveries;

    private void add(int value) {
        hash = 31 * hash + value;
    }

    private static LevelChunkSection section(ClientLevel level, int x, int y, int z) {
        if (y < level.getMinSectionY() || y > level.getMaxSectionY()) return null;
        var chunk = level.getChunkSource().getChunk(x, z, ChunkStatus.FULL, false);
        return chunk == null ? null : chunk.getSection(level.getSectionIndexFromSectionY(y));
    }

    private NeighborhoodChecks(ClientLevel level, SectionPos center) {
        add(center.x());
        add(center.y());
        add(center.z());
        for (int y = -2; y <= 17; y++) {
            for (int z = -2; z <= 17; z++) {
                for (int x = -2; x <= 17; x++) {
                    var cell = section(level, center.x() + (x >> 4), center.y() + (y >> 4), center.z() + (z >> 4));
                    add(cell == null ? -1 : Block.getId(cell.getBlockState(x & 15, y & 15, z & 15)));
                }
            }
        }
        for (int y = center.y() - 1; y <= center.y() + 1; y++) {
            for (int z = center.z() - 1; z <= center.z() + 1; z++) {
                for (int x = center.x() - 1; x <= center.x() + 1; x++) {
                    sample(level, SectionPos.of(x, y, z));
                }
            }
        }
    }

    private void sample(ClientLevel level, SectionPos pos) {
        var section = section(level, pos.x(), pos.y(), pos.z());
        if (section == null) {
            add(pos.y() < level.getMinSectionY() || pos.y() > level.getMaxSectionY() ? 1 : 0);
        } else {
            add(section.hasOnlyAir() ? 2 : 3);
            var biomes = level.registryAccess().lookupOrThrow(Registries.BIOME);
            var grid = section.getBiomes();
            for (int y = 0; y < 4; y++)
                for (int z = 0; z < 4; z++)
                    for (int x = 0; x < 4; x++) add(biomes.getId(grid.get(x, y, z).value()));
        }
        boolean hasSky = level.dimensionType().hasSkyLight();
        add(hasSky ? 1 : 0);
        var engine = level.getChunkSource().getLightEngine();
        var block = engine.getLayerListener(LightLayer.BLOCK).getDataLayerData(pos);
        var sky = hasSky ? engine.getLayerListener(LightLayer.SKY).getDataLayerData(pos) : null;
        for (int y = 0; y < 16; y++) {
            for (int z = 0; z < 16; z++) {
                for (int x = 0; x < 16; x++) {
                    add(block == null ? 16 : block.get(x, y, z));
                    add(sky == null ? 16 : sky.get(x, y, z));
                }
            }
        }
    }

    @Override public void accept(MemorySegment data) {
        if (!data.isReadOnly() || LightProbe.fingerprint(data) != hash)
            throw new AssertionError("Rust neighborhood differs from the live world");
        deliveries++;
    }

    static void verifyAndInvalidate(Minecraft client, SectionPos at) {
        var check = new NeighborhoodChecks(client.level, at);
        try (var reader = new SectionNeighborhood();
             var first = reader.capture(client, at.x(), at.y(), at.z(), check);
             var pending = reader.capture(client, at.x(), at.y(), at.z(), check)) {
            if (check.deliveries != 2 || first == null || pending == null)
                throw new AssertionError("Missing neighborhood capture");
            if (!first.publishIfCurrent(() -> {})) throw new AssertionError("Fresh result rejected");
            client.level.getChunkSource().onLightUpdate(LightLayer.BLOCK, at);
            if (pending.publishIfCurrent(() -> { throw new AssertionError("Stale result published"); }))
                throw new AssertionError("Light notification did not invalidate the capture");
        }
    }
}
