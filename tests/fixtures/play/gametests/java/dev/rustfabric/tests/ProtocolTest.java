package dev.rustfabric.tests;

import dev.rustfabric.play.ProtocolReceipt;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.util.Properties;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestDedicatedServerContext;
import net.fabricmc.fabric.api.modprotocol.v1.ModProtocolIds;
import net.fabricmc.fabric.api.modprotocol.v1.ModProtocolRegistry;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;

// Separate from the singleplayer PLAY-channel probe. One test mode per JVM
// because Fabric freezes the protocol registry before the first connection.
final class ProtocolTest {
    private ProtocolTest() {}

    private static int loopbackPort() {
        // Fabric connects to server.getPort(), which stays zero for a port-zero listen.
        try (var socket = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))) {
            return socket.getLocalPort();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    static void run(ClientGameTestContext context, String mode) {
        if (System.getProperty("fabric-mod-protocol-v1.forceCompatibleClient") != null) {
            throw new AssertionError("Forced compatibility would bypass negotiation");
        }
        boolean rejectClient = mode.equals("reject-client");
        boolean rejectServer = mode.equals("reject-server");
        if (!rejectClient && !rejectServer && !mode.equals("connect")) {
            throw new AssertionError("Unknown protocol mode " + mode);
        }

        var required = ModProtocolRegistry.get(ModProtocolIds.feature("playtest/required"));
        var optional = ModProtocolRegistry.get(ModProtocolIds.feature("playtest/advertised"));
        String clientRule = rejectClient ? ">=2" : rejectServer ? "" : ">=1.4";
        String serverRule = rejectServer ? ">=2" : rejectClient ? "" : ">=1.4";
        if (required == null || !required.version().equals("1.4.3")
                || !required.requireOnClient().equals(clientRule)
                || !required.requireOnServer().equals(serverRule)
                || optional == null || !optional.requireOnClient().isEmpty()
                || !optional.requireOnServer().isEmpty()) {
            throw new AssertionError("Incorrect protocol registration");
        }
        var settings = new Properties();
        settings.setProperty("server-ip", "127.0.0.1");
        settings.setProperty("server-port", Integer.toString(loopbackPort()));
        settings.setProperty("white-list", "true");
        settings.setProperty("enable-status", "false");
        settings.setProperty("enable-rcon", "false");
        settings.setProperty("enable-query", "false");
        settings.setProperty("max-players", "1");
        try (var server = context.worldBuilder().createServer(settings)) {
            if (rejectClient || rejectServer) {
                expectRejection(context, server);
            } else {
                for (int join = 1; join <= 2; join++) {
                    int expected = join;
                    try (var connection = server.connect()) {
                        connection.waitForChunksRender();
                        context.waitFor(game -> game.player != null
                                && ProtocolReceipt.clientJoins() == expected
                                && ProtocolReceipt.serverJoins() == expected);
                    }
                    context.waitFor(game -> game.level == null && game.player == null);
                }
            }
        }
        int joins = mode.equals("connect") ? 2 : 0;
        if (ProtocolReceipt.clientJoins() != joins || ProtocolReceipt.serverJoins() != joins) {
            throw new AssertionError("Unexpected number of PLAY transitions");
        }
        System.out.println("RUST_FABRIC_PROTOCOL_OK " + mode + " " + joins);
    }

    private static void expectRejection(ClientGameTestContext context, TestDedicatedServerContext server) {
        // server.connect() waits for a playable world. A refused client
        // should see Fabric's reason before either side can enter PLAY.
        int port = server.computeOnServer(value -> value.getPort());
        if (port <= 0) throw new AssertionError("Missing loopback server");
        context.runOnClient(game -> {
            String address = "127.0.0.1:" + port;
            var data = new ServerData("Protocol probe", address, ServerData.Type.OTHER);
            ConnectScreen.startConnecting(game.gui.screen(), game, ServerAddress.parseString(address),
                    data, false, null);
        });
        context.waitFor(game -> game.gui.screen() instanceof DisconnectedScreen || game.player != null);
        context.runOnClient(game -> {
            if (game.player != null || !(game.gui.screen() instanceof DisconnectedScreen reason)
                    || !reason.getNarrationMessage().getString().contains("Copper relay")) {
                throw new AssertionError("Expected a protocol-specific rejection");
            }
            game.gui.setScreen(new TitleScreen());
        });
    }
}
