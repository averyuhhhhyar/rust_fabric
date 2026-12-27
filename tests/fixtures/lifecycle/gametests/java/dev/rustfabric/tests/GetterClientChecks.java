package dev.rustfabric.tests;

import net.fabricmc.fabric.api.blockgetter.v2.FabricBlockGetter;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.block.Blocks;

final class GetterClientChecks {
    private static Integer read(Level level, BlockPos pos) {
        var view = (FabricBlockGetter) (Object) level;
        return view.getBlockEntityRenderData(pos) instanceof Integer value ? value : null;
    }

    static void verify(ClientGameTestContext context, TestSingleplayerContext world) {
        BlockPos pos = world.getServer().computeOnServer(server -> {
            var player = server.getPlayerList().getPlayers().getFirst();
            var level = player.level();
            var block = BuiltInRegistries.BLOCK.getOptional(Identifier.parse("rustfabric_lifecycle:beacon_brick")).orElseThrow();
            for (int offset = 6; offset <= 30; offset++) {
                var at = player.blockPosition().offset(-2, offset, -2);
                if (level.isInValidBounds(at) && level.isEmptyBlock(at)
                        && level.setBlockAndUpdate(at, block.defaultBlockState())) return at;
            }
            throw new AssertionError("No free position for render data");
        });
        try {
            context.waitFor(client -> {
                var first = read(client.level, pos);
                return first != null && first >= 0;
            }, 400);
            int first = context.computeOnClient(client -> read(client.level, pos));
            context.waitFor(client -> {
                var next = read(client.level, pos);
                return next != null && next > first;
            }, 400);
        } finally {
            world.getServer().runOnServer(server -> {
                var level = server.getPlayerList().getPlayers().getFirst().level();
                level.setBlockAndUpdate(pos, Blocks.AIR.defaultBlockState());
            });
        }
        context.waitFor(client -> client.level.isEmptyBlock(pos) && read(client.level, pos) == null, 400);
    }
}
