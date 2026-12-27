// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.generation;

import dev.rustfabric.worldedit.FlatTerrain;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.BarrelBlockEntity;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.chunk.UpgradeData;
import net.minecraft.world.level.levelgen.FlatLevelSource;
import net.minecraft.world.level.levelgen.blending.Blender;
import net.minecraft.world.level.levelgen.flat.FlatLayerInfo;
import net.minecraft.world.level.levelgen.flat.FlatLevelGeneratorSettings;

/** The test generates one private protochunk, never an entire world of containers. */
public final class FlatTileLive {
    private FlatTileLive() {}

    public static void run(GameTestHelper test) {
        var level = test.getLevel();
        var registry = level.registryAccess();
        var biome = level.getBiome(test.absolutePos(BlockPos.ZERO));
        var settings = new FlatLevelGeneratorSettings(Optional.empty(), biome, List.of());
        settings.getLayersInfo().add(new FlatLayerInfo(1, Blocks.STONE));
        settings.getLayersInfo().add(new FlatLayerInfo(1, Blocks.BARREL));
        settings.updateLayers();
        var generator = new FlatLevelSource(settings);
        var state = Blocks.BARREL.defaultBlockState();
        test.assertTrue(FlatTerrain.supported(generator) && settings.getLayers().get(1) == state,
                "Rejected or mutated a vanilla barrel layer");
        var access = LevelHeightAccessor.create(level.getMinY(), level.getHeight());
        var chunk = new ProtoChunk(new ChunkPos(-1, 1), UpgradeData.EMPTY, access,
                level.palettedContainerFactory(), null);
        var generated = generator.buildTerrain(chunk, Blender.empty(), level.getChunkSource().randomState(),
                level.structureManager(), null, Set.of(biome));
        test.assertTrue(generated.getNow(null) == chunk, "Unexpected asynchronous flat generator");
        var point = new BlockPos(-3, access.getMinY() + 1, 17);
        test.assertTrue(chunk.getBlockState(point) == state && chunk.getBlockState(point.below()).is(Blocks.STONE)
                && chunk.getBlockState(point.above()).isAir(), "Wrong generated layers");
        test.assertTrue(TerrainSnapshot.generatedTag(chunk, point, state, registry) == null,
                "Synthesized a barrel entity for an empty layer");

        // A pending record must not become a materialized block entity.
        var barrel = new BarrelBlockEntity(point, state);
        barrel.setItem(0, new ItemStack(Items.STONE, 3));
        var queued = barrel.saveWithFullMetadata(registry);
        chunk.setBlockEntityNbt(queued);
        test.assertTrue(TerrainSnapshot.generatedTag(chunk, point, state, registry) == null
                && chunk.getBlockEntityNbt(point) == queued && chunk.getBlockEntity(point) == null,
                "Pending data was consumed during capture");
        chunk.setBlockEntity(barrel);
        var tag = TerrainSnapshot.generatedTag(chunk, point, state, registry);
        test.assertTrue(tag != null && tag.getListOrEmpty("Items").size() == 1 && barrel.getItem(0).getCount() == 3,
                "Generated inventory did not survive capture");
        var other = point.offset(1, 0, 0);
        test.assertTrue(TerrainSnapshot.generatedTag(chunk, other, state, registry) == null,
                "Inventory copied into adjacent cell");
        settings.getLayersInfo().add(new FlatLayerInfo(0, Blocks.STONE));
        test.assertTrue(!FlatTerrain.supported(generator), "Invalid layer height accepted");
        System.out.println("RF_FLAT_TILE default, pending and materialized barrel layers OK");
    }
}
