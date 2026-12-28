package dev.rustfabric.tests;

import com.mojang.authlib.GameProfile;
import dev.rustfabric.play.PeerReplies;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import io.netty.util.ReferenceCountUtil;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.UUID;
import net.fabricmc.api.ModInitializer;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.InteractionResult;
import net.fabricmc.fabric.api.networking.v1.PayloadTypeRegistry;
import net.fabricmc.fabric.api.networking.v1.ServerPlayNetworking;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.Connection;
import net.minecraft.network.DisconnectionDetails;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.chat.Component;
import net.minecraft.network.codec.StreamCodec;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.custom.CustomPacketPayload;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;

public final class PlayTest implements ModInitializer {
    private static final Identifier PEER = Identifier.parse("playtest:peer");

    // The GameTest mod owns this channel independently of the Rust mod.
    private record Owned(byte value) implements CustomPacketPayload {
        static final Type<Owned> TYPE = new Type<>(Identifier.parse("playtest:owned"));

        @Override
        public Type<Owned> type() {
            return TYPE;
        }
    }

    @Override
    public void onInitialize() {
        StreamCodec<RegistryFriendlyByteBuf, Owned> codec = StreamCodec.of(
                (buffer, payload) -> buffer.writeByte(payload.value()),
                buffer -> new Owned(buffer.readByte()));
        PayloadTypeRegistry.serverboundPlay().register(Owned.TYPE, codec);
        PayloadTypeRegistry.clientboundPlay().register(Owned.TYPE, codec);
        if (!ServerPlayNetworking.registerGlobalReceiver(Owned.TYPE, (payload, context) ->
                ServerPlayNetworking.send(context.player(), new Owned((byte) ~payload.value())))) {
            throw new AssertionError("Duplicate PLAY owner");
        }
    }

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
                first.exchangeOwned();
                first.rejectOversize();
                first.rejectDifferentActor(bystander, open);
                if (PeerReplies.reply(first.player)) throw new AssertionError("Reply before negotiation");
                first.exchange(open, open);
                if (PeerReplies.reply(null) || PeerReplies.reply(level) || PeerReplies.reply(bystander.player)) {
                    throw new AssertionError("Wrong player in Java reply");
                }
                bystander.source.rustfabric$swapSource(first.player);
                if (PeerReplies.reply(bystander.player) || bystander.source.rustfabric$swapSource(null) != null) {
                    throw new AssertionError("Command source changed players");
                }
                if (!PeerReplies.reply(first.player)) throw new AssertionError("Missing Java reply");
                first.checkReplies(PEER, "reply".getBytes(StandardCharsets.US_ASCII));
                if (UseItemCallback.EVENT.invoker().interact(first.player, level, InteractionHand.MAIN_HAND)
                        != InteractionResult.CONSUME) throw new AssertionError("first listener after PLAY");
                bystander.exchange(full, stale);
                for (int size : new int[]{0, 1, 255, 256, 257, 0}) {
                    byte[] message = Arrays.copyOf(full, size);
                    if (size > 256) message[256] = (byte) 0xa5;
                    first.exchange(message, message);
                }
            }
            try (var replacement = new Peer(level, profile)) {
                if (PeerReplies.reply(replacement.player)) throw new AssertionError("Reply to reconnected player");
                replacement.exchange(full, stale);
                replacement.exchange(open, open);
                replacement.exchange(full, full);
                bystander.exchange(full, stale);
                replacement.exchangeOwned();
                replacement.checkReplies(PEER, null);
            }
            bystander.checkReplies(PEER, null);
        }
        test.succeed();
    }

    // Implemented on real server players by the test mod. The override is consumed exactly once.
    public interface SourceOverride {
        ServerPlayer rustfabric$swapSource(ServerPlayer next);
    }

    private static final class Peer implements AutoCloseable {
        private final ServerPlayer player;
        private final EmbeddedChannel channel;
        private final SourceOverride source;

        Peer(ServerLevel level, GameProfile profile) {
            var cookie = CommonListenerCookie.createInitial(profile, false);
            player = new ServerPlayer(level.getServer(), level, profile, cookie.clientInformation());
            source = (SourceOverride) player;
            var wire = new Connection(PacketFlow.SERVERBOUND);
            channel = new EmbeddedChannel(wire);
            try {
                level.getServer().getPlayerList().placeNewPlayer(wire, player, cookie);
            } catch (RuntimeException | Error error) {
                channel.finishAndReleaseAll();
                throw error;
            }
        }

        private ServerboundCustomPayloadPacket decode(Identifier id, byte[] bytes) {
            var buffer = new RegistryFriendlyByteBuf(Unpooled.buffer(280, 280), player.registryAccess());
            try {
                buffer.writeIdentifier(id);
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
                decode(PEER, new byte[258]);
                throw new AssertionError("Oversized payload was accepted");
            } catch (RuntimeException error) {
                Throwable cause = error;
                while (cause.getCause() != null) cause = cause.getCause();
                if (!(cause instanceof IllegalArgumentException)
                        || !"Oversized PLAY payload".equals(cause.getMessage())) throw error;
            }
        }

        void exchange(byte[] request, byte[] expected) {
            decode(PEER, request).handle(player.connection);
            checkReplies(PEER, expected);
        }

        // A mod can change the source after Fabric has accepted the sender.
        // Never expose another player's command privileges to this packet.
        void rejectDifferentActor(Peer other, byte[] request) {
            source.rustfabric$swapSource(other.player);
            decode(PEER, request).handle(player.connection);
            if (source.rustfabric$swapSource(null) != null) throw new AssertionError("Source replacement was not exercised");
            checkReplies(PEER, null);
            other.checkReplies(PEER, null);
        }

        void exchangeOwned() {
            decode(Owned.TYPE.id(), new byte[]{42}).handle(player.connection);
            checkReplies(Owned.TYPE.id(), new byte[]{-43});
        }

        void checkReplies(Identifier id, byte[] expected) {
            channel.runPendingTasks();
            channel.flush();
            Object packet;
            while ((packet = channel.readOutbound()) != null) {
                try {
                    if (packet instanceof ClientboundCustomPayloadPacket custom
                            && (PEER.equals(custom.payload().type().id())
                            || Owned.TYPE.equals(custom.payload().type()))) {
                        if (expected == null) throw new AssertionError("Unexpected PLAY packet");
                        checkWire(custom, id, expected);
                        expected = null;
                    }
                } finally {
                    ReferenceCountUtil.release(packet);
                }
            }
            if (expected != null) throw new AssertionError("Missing PLAY packet");
        }

        private void checkWire(ClientboundCustomPayloadPacket packet, Identifier id, byte[] expected) {
            var buffer = new RegistryFriendlyByteBuf(Unpooled.buffer(280, 280), player.registryAccess());
            try {
                ClientboundCustomPayloadPacket.GAMEPLAY_STREAM_CODEC.encode(buffer, packet);
                if (!id.equals(buffer.readIdentifier())) throw new AssertionError("Wrong channel");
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
