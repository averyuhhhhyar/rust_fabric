// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;
import com.sk89q.worldedit.world.generation.StructureType;
import com.sk89q.worldedit.world.generation.TreeType;
import java.io.IOException;
import java.nio.ByteBuffer;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.ChestBlockEntity;

/** Exercise plugin placement before the corresponding command in its isolated test area. */
public final class GenerationLive {
    private GenerationLive() {}

    private static void undo(World world, EditSession source) {
        try (var target = WorldEdit.getInstance().newEditSession(world)) {
            source.undo(target);
        }
    }

    public static void tree(GameTestHelper test, BlockPos pos, byte[] plan) throws Exception {
        var adapter = FabricAdapter.get();
        var point = adapter.adapt(pos);
        var level = test.getLevel();
        var world = adapter.fromNativeWorld(level);
        var api = WorldEdit.getInstance();
        try (var edit = api.newEditSession(world)) {
            edit.setMask(p -> false);
            test.assertTrue(!world.generateFeature(new ConfiguredFeatureType("test:missing"), edit, point),
                "Unknown feature accepted");
            world.generateTree(new TreeType("minecraft:oak"), edit, point);
            test.assertTrue(edit.size() == 0, "Tree bypassed plugin mask");
            byte[] invalid = plan.clone();
            int count = ByteBuffer.wrap(invalid).getInt(1);
            ByteBuffer.wrap(invalid).putInt(5 + 16 * count - 4, Integer.MAX_VALUE);
            try {
                FeaturePlacement.replay(edit, invalid);
                throw new AssertionError("Unknown placement state accepted");
            } catch (IOException expected) {
                test.assertTrue(edit.size() == 0, "Partially applied invalid frame");
            }
        }
        var oak = api.newEditSession(world);
        try (oak) {
            test.assertTrue(world.generateFeature(new ConfiguredFeatureType("minecraft:oak"), oak, point),
                "Direct oak feature failed");
        }
        test.assertTrue(level.getBlockState(pos).is(Blocks.OAK_LOG), "Missing direct oak");
        undo(world, oak);

        // Repeated identical attempts count toward the limit, including a failed plan.
        int id = Block.getId(Blocks.STONE.defaultBlockState());
        var rows = ByteBuffer.allocate(37).put((byte) 0).putInt(2);
        for (int i = 0; i < 2; i++) rows.putInt(point.x()).putInt(point.y()).putInt(point.z()).putInt(id);
        var limited = api.newEditSessionBuilder().world(world).maxBlocks(1).build();
        try (limited) {
            try {
                FeaturePlacement.replay(limited, rows.array());
                throw new AssertionError("Duplicate row lost");
            } catch (MaxChangedBlocksException expected) {
                test.assertTrue(limited.size() == 1, "Prefix lost");
            }
        }
        test.assertTrue(level.getBlockState(pos).is(Blocks.STONE), "Failed partial placement prefix");
        undo(world, limited);
        System.out.println("RF_TREE_API mask, ordered prefix and feature undo OK");
        RegenLive.run(test, world, point);
    }

    public static void treasure(GameTestHelper test, BlockPos pos, byte[] plan) throws Exception {
        var adapter = FabricAdapter.get();
        var level = test.getLevel();
        var world = adapter.fromNativeWorld(level);
        var edit = WorldEdit.getInstance().newEditSession(world);
        try (edit) {
            try {
                FeaturePlacement.replay(edit, java.util.Arrays.copyOf(plan, plan.length - 1));
                throw new AssertionError("Truncated treasure tag accepted");
            } catch (IOException expected) {
                test.assertTrue(edit.size() == 0, "Truncated placement left edits");
            }
            test.assertTrue(world.generateStructure(new StructureType("minecraft:buried_treasure"),
                edit, adapter.adapt(pos)), "Direct treasure generation failed");
        }
        test.assertTrue(level.getBlockEntity(pos) instanceof ChestBlockEntity chest && chest.getLootTable() != null,
            "Missing direct treasure loot table");
        undo(world, edit);
        System.out.println("RF_STRUCTURE_API sparse tags and undo OK");
    }
}
