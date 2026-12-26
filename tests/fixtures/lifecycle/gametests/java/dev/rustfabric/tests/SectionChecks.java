package dev.rustfabric.tests;

import java.lang.reflect.Method;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.minecraft.client.Minecraft;
import net.minecraft.core.SectionPos;
import net.minecraft.world.level.LightLayer;
import net.minecraft.world.level.block.Block;

/** Check native observations against ordinary Java reads in the same world. */
final class SectionChecks {
    private final Method observed;
    private SectionPos at;
    private long revision;

    SectionChecks() {
        try {
            observed = Class.forName("dev.tests.LightProbe")
                    .getMethod("observed", int.class, int.class, int.class);
        } catch (ReflectiveOperationException failure) {
            throw new AssertionError(failure);
        }
    }

    private void verify(Minecraft client) {
        var level = client.level;
        var source = level.getChunkSource();
        var section = level.getChunk(at.x(), at.z()).getSection(level.getSectionIndexFromSectionY(at.y()));
        var engine = source.getLightEngine();
        var block = engine.getLayerListener(LightLayer.BLOCK).getDataLayerData(at);
        var sky = engine.getLayerListener(LightLayer.SKY).getDataLayerData(at);
        int hash = level.dimensionType().hasSkyLight() ? 1 : 0;
        for (int y = 0; y < 16; y++) {
            for (int z = 0; z < 16; z++) {
                for (int x = 0; x < 16; x++) {
                    var state = section.getBlockState(x, y, z);
                    hash = 31 * hash + (Block.getId(state) | (state.hasBlockEntity() ? Integer.MIN_VALUE : 0));
                    hash = 31 * hash + (block == null ? 16 : block.get(x, y, z));
                    hash = 31 * hash + (sky == null ? 16 : sky.get(x, y, z));
                }
            }
        }
        try {
            long sample = (Long) observed.invoke(null, at.x(), at.y(), at.z());
            if ((sample >>> 32) <= revision || (int) sample != hash)
                throw new AssertionError("Expected a fresh section " + at + " with hash " + hash
                        + " after " + revision + ", observed " + (sample >>> 32) + " / " + (int) sample);
            revision = sample >>> 32;
        } catch (ReflectiveOperationException failure) {
            throw new AssertionError(failure);
        }
    }

    void run(ClientGameTestContext context) {
        context.runOnClient(client -> {
            at = SectionPos.of(client.getCameraEntity().blockPosition());
            verify(client);
            // A notification for the original section without modifying any blocks.
            client.level.getChunkSource().onLightUpdate(LightLayer.BLOCK, at);
        });
        context.waitTicks(2);
        context.runOnClient(this::verify);
        System.out.println("RUST_FABRIC_LIT_SECTION_CHECKED");
    }
}
