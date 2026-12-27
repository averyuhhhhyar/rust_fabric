// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.block.BlockTypes;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.world.Container;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;

/** The same server player drives an edit, a history replay and a navigation search. */
final class MovementLive {
    private MovementLive() {}

    static void run(GameTestHelper test, CoreMcPlayer actor) throws Exception {
        var api = WorldEdit.getInstance();
        var level = test.getLevel();
        var pos = test.absolutePos(new BlockPos(2, 2, 2));
        var point = FabricAdapter.get().adapt(pos);
        var world = actor.getWorld();
        level.setBlockAndUpdate(pos, Blocks.CHEST.defaultBlockState());
        ((Container) level.getBlockEntity(pos)).setItem(0, new ItemStack(Items.GOLD_INGOT, 9));

        var edit = api.newEditSessionBuilder().locatableActor(actor).maxBlocks(2).build();
        try (edit) {
            test.assertTrue(edit.setBlock(point, BlockTypes.DIRT.getDefaultState()), "Queue first edit");
            test.assertTrue(edit.setBlock(point, BlockTypes.STONE.getDefaultState()), "Queue replacement");
            test.assertTrue(edit.size() == 1 && edit.getBlock(point).getBlockType() == BlockTypes.CHEST,
                "Distinct history contents before commit");
            test.assertTrue(edit.getBlockWithBuffer(point).getBlockType() == BlockTypes.STONE,
                "Buffered read lost final state");
            try {
                edit.setBlock(point, BlockTypes.GLASS.getDefaultState());
                throw new AssertionError("Change limit ignored");
            } catch (MaxChangedBlocksException limit) {
                test.assertTrue(limit.getBlockLimit() == 2, "Reported block limit");
            }
        }
        test.assertTrue(level.getBlockState(pos).is(Blocks.STONE), "Close did not commit");
        try (var destination = api.newEditSession(world)) {
            edit.undo(destination);
            var item = ((Container) level.getBlockEntity(pos)).getItem(0);
            test.assertTrue(item.is(Items.GOLD_INGOT) && item.getCount() == 9, "Undo lost block entity data");
            edit.redo(destination);
            test.assertTrue(level.getBlockState(pos).is(Blocks.STONE) && destination.size() == 0,
                "Redo wrote the wrong state or recorded history");
        }

        for (int dy = 1; dy <= 3; dy++) level.setBlockAndUpdate(pos.above(dy), Blocks.AIR.defaultBlockState());
        actor.findFreePosition(new Location(world, point.toVector3()));
        test.assertTrue(actor.getLocation().toVector().toBlockPoint().equals(point.add(0, 1, 0)),
            "Live player did not move above obstacle");
        test.assertTrue(actor.ascendUpwards(1), "Blocked ascent through clear cells");
        test.assertTrue(level.getBlockState(pos.above()).is(Blocks.GLASS)
            && actor.getLocation().toVector().toBlockPoint().equals(point.add(0, 2, 0)), "Missing glass platform");
    }
}
