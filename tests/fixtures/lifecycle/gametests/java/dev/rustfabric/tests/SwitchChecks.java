package dev.rustfabric.tests;

import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.BlockStateProperties;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/** A real server interaction, authoritative client update and persistence across world reopening. */
record SwitchChecks(BlockPos position) {
    private static Block dial() {
        return BuiltInRegistries.BLOCK.getOptional(Identifier.parse("rustfabric_lifecycle:dial")).orElseThrow();
    }

    private static BlockState state(boolean lit) {
        return dial().defaultBlockState().setValue(BlockStateProperties.HORIZONTAL_FACING, Direction.WEST)
            .setValue(BlockStateProperties.LIT, lit);
    }

    static SwitchChecks place(ClientGameTestContext context, TestSingleplayerContext world) {
        BlockPos pos = world.getServer().computeOnServer(server -> {
            var player = server.getPlayerList().getPlayers().getFirst();
            var level = player.level();
            for (int y = 6; y <= 30; y++) {
                var at = player.blockPosition().offset(-3, y, 1);
                if (level.isInValidBounds(at) && level.isEmptyBlock(at) && level.setBlockAndUpdate(at, state(false))) {
                    return at;
                }
            }
            throw new AssertionError("No free position for switch");
        });
        var saved = new SwitchChecks(pos);
        saved.toggle(context, world, false);
        return saved;
    }

    private void observe(ClientGameTestContext context, boolean lit) {
        context.waitFor(client -> client.level.getBlockState(position) == state(lit), 400);
        context.runOnClient(client -> {
            var models = client.getModelManager().getBlockStateModelSet();
            if (models.get(state(lit)) == models.get(state(!lit))) {
                throw new AssertionError("Both light states resolved to one model");
            }
        });
    }

    void toggle(ClientGameTestContext context, TestSingleplayerContext world, boolean current) {
        observe(context, current);
        world.getServer().runOnServer(server -> {
            var player = server.getPlayerList().getPlayers().getFirst();
            Level level = player.level();
            var before = level.getBlockState(position);
            var hit = new BlockHitResult(Vec3.atCenterOf(position), Direction.UP, position, false);
            if (before != state(current)
                    || before.useWithoutItem(level, player, hit) != InteractionResult.SUCCESS_SERVER
                    || level.getBlockState(position) != state(!current)) {
                throw new AssertionError("Server rejected or lost the switch transition");
            }
        });
        observe(context, !current);
    }

    void afterReload(ClientGameTestContext context) {
        observe(context, true);
    }
}
