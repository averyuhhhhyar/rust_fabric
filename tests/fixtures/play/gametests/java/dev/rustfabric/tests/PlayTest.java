package dev.rustfabric.tests;

import com.mojang.authlib.GameProfile;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import io.netty.util.ReferenceCountUtil;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.UUID;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.Connection;
import net.minecraft.network.DisconnectionDetails;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;

public final class PlayTest {
    private static final Identifier PEER = Identifier.parse("playtest:peer");

    @GameTest
    public void scopedReplies(GameTestHelper test) {
        var level = test.getLevel();
        var profile = new GameProfile(UUID.randomUUID(), "EchoOne");
        var other = new GameProfile(UUID.randomUUID(), "EchoTwo");
        byte[] open = "open".getBytes(StandardCharsets.US_ASCII);
        byte[] stale = "stale".getBytes(StandardCharsets.US_ASCII);
        byte[] full = new byte[256];
        for (int i = 0; i < full.length; ++i) full[i] = (byte) i;
        try (var bystander = new Peer(level, other)) {
            try (var first = new Peer(level, profile)) {
                first.rejectOversize();
                first.exchange(open, open);
                bystander.exchange(full, stale);
                first.exchange(full, full);
            }
            try (var replacement = new Peer(level, profile)) {
                replacement.exchange(full, stale);
                replacement.exchange(open, open);
                replacement.exchange(full, full);
                bystander.exchange(full, stale);
                replacement.checkReplies(null);
            }
            bystander.checkReplies(null);
        }
        test.succeed();
    }

    private static final class Peer implements AutoCloseable {
        private final ServerPlayer player;
        private final EmbeddedChannel channel;

        Peer(ServerLevel level, GameProfile profile) {
            var cookie = CommonListenerCookie.createInitial(profile, false);
            player = new ServerPlayer(level.getServer(), level, profile, cookie.clientInformation());
            var wire = new Connection(PacketFlow.SERVERBOUND);
            channel = new EmbeddedChannel(wire);
            try {
                level.getServer().getPlayerList().placeNewPlayer(wire, player, cookie);
            } catch (RuntimeException | Error error) {
                channel.finishAndReleaseAll();
                throw error;
            }
        }

        private ServerboundCustomPayloadPacket decode(byte[] bytes) {
            var buffer = new RegistryFriendlyByteBuf(Unpooled.buffer(280, 280), player.registryAccess());
            try {
                buffer.writeIdentifier(PEER);
                buffer.writeBytes(bytes);
                try {
                    return ServerboundCustomPayloadPacket.STREAM_CODEC.decode(buffer);
                } catch (RuntimeException error) {
                    if (buffer.readableBytes() != bytes.length) {
                        throw new AssertionError("Rejected after consuming the payload", error);
                    }
                    throw error;
                }
            } finally {
                buffer.release();
            }
        }

        void rejectOversize() {
            try {
                decode(new byte[257]);
                throw new AssertionError("Oversized payload was accepted");
            } catch (RuntimeException error) {
                Throwable cause = error;
                while (cause.getCause() != null) cause = cause.getCause();
                if (!(cause instanceof IllegalArgumentException)
                        || !"Oversized PLAY payload".equals(cause.getMessage())) throw error;
            }
        }

        void exchange(byte[] request, byte[] expected) {
            decode(request).handle(player.connection);
            checkReplies(expected);
        }

        void checkReplies(byte[] expected) {
            channel.runPendingTasks();
            channel.flush();
            Object packet;
            while ((packet = channel.readOutbound()) != null) {
                try {
                    if (packet instanceof ClientboundCustomPayloadPacket custom
                            && PEER.equals(custom.payload().type().id())) {
                        if (expected == null) throw new AssertionError("Unexpected PLAY packet");
                        checkWire(custom, expected);
                        expected = null;
                    }
                } finally {
                    ReferenceCountUtil.release(packet);
                }
            }
            if (expected != null) throw new AssertionError("Missing PLAY packet");
        }

        private void checkWire(ClientboundCustomPayloadPacket packet, byte[] expected) {
            var buffer = new RegistryFriendlyByteBuf(Unpooled.buffer(280, 280), player.registryAccess());
            try {
                ClientboundCustomPayloadPacket.GAMEPLAY_STREAM_CODEC.encode(buffer, packet);
                if (!PEER.equals(buffer.readIdentifier())) throw new AssertionError("Wrong channel");
                var actual = new byte[buffer.readableBytes()];
                buffer.readBytes(actual);
                if (!Arrays.equals(actual, expected)) throw new AssertionError("Wrong PLAY bytes");
            } finally {
                buffer.release();
            }
        }

        @Override
        public void close() {
            try {
                player.connection.onDisconnect(new DisconnectionDetails(Component.literal("Fixture complete")));
            } finally {
                channel.finishAndReleaseAll();
            }
        }
    }
}
