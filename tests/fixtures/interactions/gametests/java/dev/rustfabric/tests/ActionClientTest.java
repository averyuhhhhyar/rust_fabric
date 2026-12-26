package dev.rustfabric.tests;

import dev.rustfabric.actions.Trace;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.event.player.AttackBlockCallback;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.minecraft.core.Direction;
import net.minecraft.world.phys.BlockHitResult;

import static net.minecraft.world.InteractionHand.*;
import static net.minecraft.world.InteractionResult.*;

public final class ActionClientTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext context) {
        try (var world = context.worldBuilder().create()) {
            world.getConnection().waitForChunksRender();
            context.runOnClient(client -> {
                var player = client.player;
                var level = client.level;
                if (player == null || level == null) throw new AssertionError("No client level");
                var pos = player.blockPosition();
                var hit = new BlockHitResult(player.position(), Direction.UP, pos, false);
                var attack = AttackBlockCallback.EVENT.invoker();
                var block = UseBlockCallback.EVENT.invoker();
                var item = UseItemCallback.EVENT.invoker();
                if (attack.interact(player, level, MAIN_HAND, pos, Direction.UP) != PASS
                        || attack.interact(player, level, OFF_HAND, pos, Direction.UP) != PASS
                        || item.interact(player, level, MAIN_HAND) != PASS
                        || item.interact(player, level, OFF_HAND) != PASS) {
                    throw new AssertionError("Server interaction ran on a client world");
                }
                if (block.interact(player, level, MAIN_HAND, hit) != CONSUME
                        || block.interact(player, level, OFF_HAND, hit) != CONSUME) {
                    throw new AssertionError("Unfiltered continuation mismatch");
                }
                for (int i = 0; i <= 134; ++i) {
                    if (Trace.hits(i) != 0) throw new AssertionError("Unexpected callback " + i);
                }
                if (Trace.hits(135) != 1 || Trace.hits(136) != 2) {
                    throw new AssertionError("Wrong hand or continuation");
                }
                System.out.println("RUST_FABRIC_ACTIONS_CLIENT_OK");
            });
        }
    }
}
