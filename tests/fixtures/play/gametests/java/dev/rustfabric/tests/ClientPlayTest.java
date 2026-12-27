package dev.rustfabric.tests;

import dev.rustfabric.play.ClientReceipt;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.world.TestWorldSave;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.minecraft.resources.Identifier;

public final class ClientPlayTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext context) {
        String mode = System.getenv("RUST_FABRIC_PROTOCOL_TEST");
        if (mode != null) {
            ProtocolTest.run(context, mode);
            return;
        }
        context.runOnClient(client -> {
            var channels = ClientPlayNetworking.getGlobalReceivers();
            if (!channels.contains(Identifier.parse("playtest:mirror"))
                    || !channels.contains(Identifier.parse("playtest:down"))
                    || channels.contains(Identifier.parse("playtest:peer"))
                    || channels.contains(Identifier.parse("playtest:owned"))) {
                throw new AssertionError("Incorrect client receivers");
            }
        });
        TestWorldSave save;
        try (var world = context.worldBuilder().create()) {
            save = world.getWorldSave();
            world.getServer().runOnServer(server -> {
                var channels = ServerPlayNetworking.getGlobalReceivers();
                if (channels.contains(Identifier.parse("playtest:down"))
                        || !channels.contains(Identifier.parse("playtest:mirror"))) {
                    throw new AssertionError("Incorrect server receivers");
                }
            });
            context.waitFor(client -> ClientReceipt.completed() == 1);
        }
        context.waitFor(client -> client.player == null && client.level == null);
        try (var world = save.open()) {
            world.getConnection().waitForChunksRender();
            context.waitFor(client -> ClientReceipt.completed() == 2);
            context.waitTicks(2);
            if (ClientReceipt.completed() != 2) throw new AssertionError("Duplicate delivery");
        }
        System.out.println("RUST_FABRIC_CLIENT_PLAY_OK");
    }
}
