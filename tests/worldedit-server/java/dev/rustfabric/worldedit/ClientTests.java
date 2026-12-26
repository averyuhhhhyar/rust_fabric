package dev.rustfabric.worldedit;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents;
import net.minecraft.client.Minecraft;

/** Exercise Minecraft's client command sender and interaction manager on both supported connection types. */
public final class ClientTests implements ClientModInitializer, FabricClientGameTest {
    // All accesses are on the Minecraft client thread.
    private static List<Feedback.Message> received;

    @Override
    public void onInitializeClient() {
        ClientReceiveMessageEvents.GAME.register((text, overlay) -> {
            if (received != null) {
                received.add(Observations.message(Minecraft.getInstance().player.registryAccess(), text, overlay));
            }
        });
    }

    static void begin() {
        if (received != null) throw new IllegalStateException("Overlapping client captures");
        received = new ArrayList<>();
    }

    static List<Feedback.Message> end() {
        var messages = List.copyOf(received);
        received = null;
        return messages;
    }

    // WorldEdit 7.4.7's non-daemon saver remains idle for 60 seconds after a
    // disconnect. Give it time to finish before the client's 15-second exit
    // watchdog starts. Never interrupt or change the mod's executor.
    private static void awaitSessionSaver(ClientGameTestContext context) {
        for (Thread thread : Thread.getAllStackTraces().keySet()) {
            if (thread.isDaemon() || !thread.getName().startsWith("WorldEdit Session Saver - ")) continue;
            long started = System.nanoTime();
            try {
                while (!thread.join(Duration.ofMillis(250))) {
                    if (System.nanoTime() - started > Duration.ofSeconds(75).toNanos()) {
                        throw new AssertionError("WorldEdit session saver remained alive after world close");
                    }
                    context.waitTick();
                }
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
                throw new IllegalStateException("Interrupted waiting for WorldEdit session saver", e);
            }
            System.out.println("Session saver terminated after " + Duration.ofNanos(System.nanoTime() - started));
        }
    }

    private static int loopbackPort() {
        // Fabric connects to server.getPort(), which stays zero for a port-zero listen.
        try (var socket = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))) {
            return socket.getLocalPort();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    @Override
    public void runTest(ClientGameTestContext context) {
        var builder = context.worldBuilder().adjustSettings(settings -> settings.setAllowCommands(true));
        String host = System.getProperty("rustfabric.tests.host", "");
        switch (host) {
            case "singleplayer" -> {
                try (var world = builder.create()) {
                    new ConnectedTranscript(context, world.getServer(), world.getConnection()).run(host);
                }
            }
            case "multiplayer" -> {
                // The Fabric client-test host manages offline authentication and whitelists this one local player.
                var options = new Properties();
                options.setProperty("server-ip", "127.0.0.1");
                options.setProperty("server-port", Integer.toString(loopbackPort()));
                options.setProperty("white-list", "true");
                options.setProperty("enable-status", "false");
                options.setProperty("enable-rcon", "false");
                options.setProperty("enable-query", "false");
                options.setProperty("max-players", "1");
                options.setProperty("view-distance", "16");
                options.setProperty("simulation-distance", "12");
                try (var server = builder.createServer(options);
                     var connection = server.connect()) {
                    new ConnectedTranscript(context, server, connection).run(host);
                }
            }
            default -> throw new IllegalStateException("Missing client test host");
        }
        awaitSessionSaver(context);
        System.out.println("RUST_FABRIC_WORLDEDIT_DONE");
    }
}
