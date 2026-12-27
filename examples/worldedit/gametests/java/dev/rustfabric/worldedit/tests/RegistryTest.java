// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.registry.state.DirectionalProperty;
import com.sk89q.worldedit.registry.state.EnumProperty;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.block.BlockCategory;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.item.ItemCategory;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.item.ItemTypes;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.registries.Registries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.tags.BlockTags;
import net.minecraft.tags.ItemTags;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;

/** Use the server's actual state domains and tag contents, including data-pack additions. */
public final class RegistryTest {
    @GameTest
    public void fabricRegistries(GameTestHelper test) {
        var manager = WorldEdit.getInstance().getPlatformManager();
        var platform = FabricWorldEdit.getPlatform();
        var server = test.getLevel().getServer();
        test.assertTrue(manager.isInitialized() && platform.isHookingEvents(), "Platform not ready");
        test.assertTrue(manager.queryCapability(Capability.GAME_HOOKS) == platform, "Selected hooks");
        test.assertTrue(manager.getConfiguration() == platform.getConfiguration(), "Selected configuration");
        test.assertTrue(platform.serverRegistryAccess() == server.registryAccess(), "Wrong server registry");
        var adapter = FabricAdapter.get();
        test.assertTrue(BlockTypes.DETECTOR_RAIL == adapter.fromNativeBlock(Blocks.DETECTOR_RAIL), "Block alias");
        test.assertTrue(BlockTypes.DETECTOR_RAIL.getItemType() == ItemTypes.DETECTOR_RAIL, "Matching item");
        test.assertTrue(BlockTypes.DETECTOR_RAIL.getPropertyMap().get("shape") instanceof EnumProperty shape
            && Set.copyOf(shape.values()).equals(Set.of("north_south", "east_west", "ascending_north",
                "ascending_south", "ascending_east", "ascending_west")), "Detector rail domain");
        test.assertTrue(BlockTypes.CHEST.getPropertyMap().get("facing") instanceof DirectionalProperty, "Typed facing");

        for (var block : List.of(Blocks.DETECTOR_RAIL, Blocks.CHEST, Blocks.OAK_LOG, Blocks.STONE)) {
            var type = adapter.fromNativeBlock(block);
            test.assertTrue(adapter.toNativeBlockState(type.getDefaultState()) == block.defaultBlockState(),
                "Non-default state for " + type);
            test.assertTrue(BlockStateIdAccess.getBlockStateId(type.getFuzzyMatcher()) == -1,
                "Fuzzy state assigned an exact id");
            var actual = block.getStateDefinition().getPossibleStates();
            test.assertTrue(type.getAllStates().size() == actual.size(), "State count for " + type);
            for (var state : actual) {
                var canonical = adapter.fromNativeBlockState(state);
                int id = Block.getId(state);
                test.assertTrue(BlockStateIdAccess.getBlockStateId(canonical) == id, "Forward state id");
                test.assertTrue(BlockStateIdAccess.getBlockStateById(id) == canonical, "Reverse state id");
                test.assertTrue(platform.getTransmogrifier().transmogToMinecraft(canonical) == state,
                    "Failed state conversion at " + id);
            }
        }
        test.assertTrue(BlockStateIdAccess.getBlockStateById(Integer.MAX_VALUE) == null, "Invalid id became air");

        var logs = new HashSet<BlockType>();
        var items = new HashSet<ItemType>();
        var access = server.registryAccess();
        access.lookupOrThrow(Registries.BLOCK).get(BlockTags.LOGS).orElseThrow()
            .forEach(entry -> logs.add(adapter.fromNativeBlock(entry.value())));
        access.lookupOrThrow(Registries.ITEM).get(ItemTags.LOGS).orElseThrow()
            .forEach(entry -> items.add(adapter.fromNativeItem(entry.value())));
        test.assertTrue(BlockCategory.REGISTRY.get("logs").getAll().equals(logs), "Server block tag");
        test.assertTrue(ItemCategory.REGISTRY.get("minecraft:logs").getAll().equals(items), "Server item tag");

        var fixer = platform.getDataFixer();
        String oldState = "minecraft:oak_log[axis=x]";
        var upgraded = fixer.fixUp(DataFixer.FixTypes.BLOCK_STATE, oldState, Constants.DATA_VERSION_MC_1_13_2);
        test.assertTrue(oldState.equals(upgraded), "Legacy block state fields: " + upgraded);
        System.out.println("RF_REGISTRY live state ids, typed properties, tags and state conversion OK");
        test.succeed();
    }
}
