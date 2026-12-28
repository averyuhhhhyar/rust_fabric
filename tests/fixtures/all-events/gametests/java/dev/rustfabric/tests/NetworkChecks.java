package dev.rustfabric.tests;

import io.netty.buffer.Unpooled;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.util.List;
import java.util.Properties;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicIntegerArray;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestDedicatedServerContext;
import net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationConnectionEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientConfigurationNetworking;
import net.fabricmc.fabric.api.client.networking.v1.ClientLoginNetworking;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayNetworking;
import net.fabricmc.fabric.api.client.networking.v1.ServerboundConfigurationChannelEvents;
import net.fabricmc.fabric.api.client.networking.v1.ServerboundPlayChannelEvents;
import net.fabricmc.fabric.api.networking.v1.ClientboundConfigurationChannelEvents;
import net.fabricmc.fabric.api.networking.v1.ClientboundPlayChannelEvents;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.fabricmc.fabric.api.networking.v1.ServerConfigurationConnectionEvents;
import net.fabricmc.fabric.api.networking.v1.ServerConfigurationNetworking;
import net.fabricmc.fabric.api.networking.v1.ServerLoginConnectionEvents;
import net.fabricmc.fabric.api.networking.v1.ServerLoginNetworking;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.DisconnectedScreen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.network.FriendlyByteBuf;
import net.minecraft.network.chat.Component;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;

/** Optional second stage with one loopback server and three consecutive connections. */
final class NetworkChecks {
    private enum Phase { LOGIN, CONFIGURATION, PLAY }

    private static volatile Phase phase = Phase.LOGIN;
    private static final Identifier CHANNEL = Identifier.parse("rustfabric_events:temporary");
    private static final AtomicIntegerArray dispatches = new AtomicIntegerArray(136);
    private static final AtomicInteger channels = new AtomicInteger();
    private static final AtomicInteger replies = new AtomicInteger();

    private record Notice() implements CustomPacketPayload {
        static final Type<Notice> TYPE = new Type<>(CHANNEL);

        @Override
        public Type<Notice> type() {
            return TYPE;
        }
    }

    // Count dispatcher entries on the thread chosen by Fabric. Retain no packet or actor.
    static void enter(int id) {
        switch (id) {
            case 91, 99, 123, 124, 127, 129, 131, 133, 135 -> dispatches.incrementAndGet(id);
            default -> { }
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

    static void run(ClientGameTestContext context) {
        System.out.println("RUST_FABRIC_NETWORK_BEGIN");
        context.runOnClient(game -> install());
        var settings = new Properties();
        settings.setProperty("server-ip", "127.0.0.1");
        settings.setProperty("server-port", Integer.toString(loopbackPort()));
        settings.setProperty("white-list", "true");
        settings.setProperty("enable-status", "false");
        settings.setProperty("enable-rcon", "false");
        settings.setProperty("enable-query", "false");
        settings.setProperty("max-players", "1");
        try (var server = context.worldBuilder().createServer(settings)) {
            rejected(context, server, Phase.LOGIN, 124, 127);
            rejected(context, server, Phase.CONFIGURATION, 91, 99);
            phase = Phase.PLAY;
            try (var connection = server.connect()) {
                connection.waitForChunksRender();
                server.runOnServer(game -> {
                    var listener = game.getPlayerList().getPlayers().getFirst().connection;
                    check(ServerPlayNetworking.registerReceiver(listener, Notice.TYPE, (payload, ctx) -> unexpected()));
                    check(ServerPlayNetworking.unregisterReceiver(listener, CHANNEL) != null);
                });
                context.runOnClient(game -> {
                    check(ClientPlayNetworking.registerReceiver(Notice.TYPE, (payload, ctx) -> unexpected()));
                    check(ClientPlayNetworking.unregisterReceiver(CHANNEL) != null);
                });
                context.waitFor(game -> channels.get() == 15, 300);
                check(replies.get() == 1);
            }
        }
        for (int id : List.of(91, 99, 123, 124, 127, 129, 131, 133, 135)) {
            if (dispatches.get(id) != 1) throw new AssertionError(id + " entries: " + dispatches.get(id));
        }
        System.out.println("RUST_FABRIC_NETWORK_OK phases=3 entries=9");
    }

    private static void install() {
        var codec = StreamCodec.unit(new Notice());
        PayloadTypeRegistry.serverboundConfiguration().register(Notice.TYPE, codec);
        PayloadTypeRegistry.clientboundConfiguration().register(Notice.TYPE, codec);
        PayloadTypeRegistry.serverboundPlay().register(Notice.TYPE, codec);
        PayloadTypeRegistry.clientboundPlay().register(Notice.TYPE, codec);
        check(ClientLoginNetworking.registerGlobalReceiver(CHANNEL, (game, listener, bytes, callbacks) -> {
            check(bytes.readableBytes() == 1 && bytes.readByte() == 42);
            return CompletableFuture.completedFuture(new FriendlyByteBuf(Unpooled.wrappedBuffer(new byte[]{43})));
        }));
        ServerLoginConnectionEvents.QUERY_START.register((listener, server, sender, synchronizer) -> {
            if (phase == Phase.LOGIN) {
                listener.disconnect(reason());
            } else if (phase == Phase.PLAY) {
                check(ServerLoginNetworking.registerReceiver(listener, CHANNEL, (owner, peer, ok, bytes, sync, out) -> {
                    check(ok && bytes.readableBytes() == 1 && bytes.readByte() == 43);
                    replies.incrementAndGet();
                }));
                sender.sendPacket(CHANNEL, new FriendlyByteBuf(Unpooled.wrappedBuffer(new byte[]{42})));
            }
        });
        ServerConfigurationConnectionEvents.CONFIGURE.register((listener, server) -> {
            if (phase == Phase.CONFIGURATION) {
                listener.disconnect(reason());
            } else if (phase == Phase.PLAY) {
                check(ServerConfigurationNetworking.registerReceiver(listener, Notice.TYPE, (payload, ctx) -> unexpected()));
                check(ServerConfigurationNetworking.unregisterReceiver(listener, CHANNEL) != null);
            }
        });
        ClientConfigurationConnectionEvents.START.register((listener, client) -> {
            if (phase == Phase.PLAY) {
                check(ClientConfigurationNetworking.registerReceiver(Notice.TYPE, (payload, ctx) -> unexpected()));
                check(ClientConfigurationNetworking.unregisterReceiver(CHANNEL) != null);
            }
        });
        ClientboundConfigurationChannelEvents.UNREGISTER.register((peer, out, server, ids) -> removed(ids, 1));
        ServerboundConfigurationChannelEvents.UNREGISTER.register((peer, out, client, ids) -> removed(ids, 2));
        ClientboundPlayChannelEvents.UNREGISTER.register((peer, out, server, ids) -> removed(ids, 4));
        ServerboundPlayChannelEvents.UNREGISTER.register((peer, out, client, ids) -> removed(ids, 8));
    }

    private static void removed(List<Identifier> ids, int bit) {
        if (ids.contains(CHANNEL)) {
            check((channels.getAndUpdate(previous -> previous | bit) & bit) == 0);
        }
    }

    private static Component reason() {
        return Component.literal("Event probe " + phase);
    }

    private static void rejected(ClientGameTestContext context, TestDedicatedServerContext server,
            Phase expected, int clientId, int serverId) {
        phase = expected;
        int port = server.computeOnServer(value -> value.getPort());
        check(port > 0);
        context.runOnClient(game -> {
            String address = "127.0.0.1:" + port;
            var data = new ServerData("Event probe", address, ServerData.Type.OTHER);
            ConnectScreen.startConnecting(game.gui.screen(), game, ServerAddress.parseString(address),
                    data, false, null);
        });
        context.waitFor(game -> game.gui.screen() instanceof DisconnectedScreen || game.player != null, 400);
        context.runOnClient(game -> {
            check(game.player == null && game.gui.screen() instanceof DisconnectedScreen screen
                    && screen.getNarrationMessage().getString().contains(reason().getString()));
        });
        context.waitFor(game -> dispatches.get(clientId) == 1 && dispatches.get(serverId) == 1, 300);
        System.out.println("RUST_FABRIC_NETWORK_REJECTED " + expected);
    }

    private static void unexpected() {
        throw new AssertionError("Temporary channel should never receive a payload");
    }

    private static void check(boolean condition) {
        if (!condition) throw new AssertionError("Unexpected network state in " + phase);
    }
}
