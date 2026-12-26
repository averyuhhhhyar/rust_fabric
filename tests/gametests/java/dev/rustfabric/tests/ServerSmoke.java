package dev.rustfabric.tests;

import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.gametest.framework.GameTestHelper;

public final class ServerSmoke {
    @GameTest
    public void tick(GameTestHelper context) {
        context.runAfterDelay(3, () -> {
            System.out.println("RUST_FABRIC_SERVER_OK");
            context.succeed();
        });
    }
}
