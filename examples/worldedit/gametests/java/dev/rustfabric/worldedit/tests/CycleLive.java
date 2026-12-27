// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.tool.BlockDataCyler;
import com.sk89q.worldedit.coremc.CoreMcPermissionsProvider;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.item.ItemTypes;
import java.util.Set;
import java.util.function.Consumer;
import net.fabricmc.fabric.api.event.player.AttackBlockCallback;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.properties.BlockStateProperties;
import net.minecraft.world.phys.BlockHitResult;

import static net.minecraft.core.Direction.UP;
import static net.minecraft.world.InteractionHand.MAIN_HAND;
import static net.minecraft.world.InteractionResult.SUCCESS;

final class CycleLive {
    private CycleLive() {}

    static void run(GameTestHelper test, CoreMcPlayer actor, ServerPlayer player, LocalSession session,
            Consumer<String> commands) {
        var api = WorldEdit.getInstance();
        var config = api.getConfiguration();
        var platform = api.getPlatformManager().queryCapability(Capability.GAME_HOOKS);
        var allowed = config.allowedDataCycleBlocks;
        var original = CoreMcPermissionsProvider.current();
        var level = player.level();
        var at = test.absolutePos(new BlockPos(1, 3, 1));
        var before = level.getBlockState(at);
        test.assertTrue(before.isAir(), "Cycler needs an empty cell");
        var target = new Location(actor.getWorld(), at.getX(), at.getY(), at.getZ());
        var hit = new BlockHitResult(player.position(), UP, at, false);
        var use = UseBlockCallback.EVENT.invoker();
        var attack = AttackBlockCallback.EVENT.invoker();
        var initial = Blocks.OAK_TRAPDOOR.defaultBlockState();
        try {
            level.setBlock(at, initial, 3);
            commands.accept("/tool cycler");
            var tool = (BlockDataCyler) session.getTool(ItemTypes.STICK);
            test.assertTrue(tool != null && session.getTool(ItemTypes.STICK) == tool, "Missing command cycler");
            config.allowedDataCycleBlocks = Set.of("minecraft:stone");
            CoreMcPermissionsProvider.setCurrent(new CoreMcPermissionsProvider() {
                @Override public boolean hasPermission(ServerPlayer source, String permission) {
                    if (source == player && permission.equals("worldedit.override.data-cycler")) return false;
                    return original.hasPermission(source, permission);
                }
                @Override public void registerPermission(String permission) { original.registerPermission(permission); }
            });
            test.assertTrue(use.interact(player, level, MAIN_HAND, hit) == SUCCESS && level.getBlockState(at) == initial,
                "Command ignored the platform veto");
            config.allowedDataCycleBlocks = Set.of("minecraft:oak_trapdoor");
            test.assertTrue(attack.interact(player, level, MAIN_HAND, at, UP) == SUCCESS, "Property selection failed");
            test.assertTrue(tool.actPrimary(platform, config, actor, session, target, Direction.UP)
                && level.getBlockState(at).getValue(BlockStateProperties.HALF) != initial.getValue(BlockStateProperties.HALF),
                "API did not receive the command-selected half");
            test.assertTrue(tool.actSecondary(platform, config, actor, session, target, Direction.UP),
                "API selection failed");
            test.assertTrue(use.interact(player, level, MAIN_HAND, hit) == SUCCESS
                && level.getBlockState(at).getValue(BlockStateProperties.OPEN), "Command lost API selection");

            commands.accept("/tool cycler");
            var replacement = session.getTool(ItemTypes.STICK);
            test.assertTrue(replacement instanceof BlockDataCyler && replacement != tool, "Rebind reused an old tool");
            tool.actSecondary(platform, config, actor, session, target, Direction.UP);
            CoreMcPermissionsProvider.setCurrent(original);
            config.allowedDataCycleBlocks = Set.of("minecraft:stone");
            test.assertTrue(use.interact(player, level, MAIN_HAND, hit) == SUCCESS
                && level.getBlockState(at).getValue(BlockStateProperties.HORIZONTAL_FACING)
                    != initial.getValue(BlockStateProperties.HORIZONTAL_FACING), "Stale selection or lost override");
            System.out.println("RF_CYCLE_API provider allowlist selection exchange replacement OK");
        } finally {
            CoreMcPermissionsProvider.setCurrent(original);
            config.allowedDataCycleBlocks = allowed;
            level.setBlock(at, before, 3);
            session.clearHistory();
        }
    }
}
