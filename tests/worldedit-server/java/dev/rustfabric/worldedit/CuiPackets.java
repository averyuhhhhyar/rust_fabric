package dev.rustfabric.worldedit;

import io.netty.buffer.Unpooled;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Set;
import net.minecraft.network.RegistryFriendlyByteBuf;
import net.minecraft.network.protocol.common.ClientboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.ServerboundCustomPayloadPacket;
import net.minecraft.network.protocol.common.custom.DiscardedPayload;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;

/** Drive the real selection protocol through its registered PLAY codecs on the server thread. */
final class CuiPackets {
    private static final Identifier ID = Identifier.parse("worldedit:cui");
    private static final Set<String> HANDSHAKES = Set.of("v|4", "V|4", "+v|4", "v|bad");

    static void receive(ServerLevel level, ServerPlayer player, String body) {
        var server = level.getServer();
        if (!server.isSameThread() || server.getPlayerList().getPlayer(player.getUUID()) != player
                || !player.connection.isAcceptingMessages()) throw new AssertionError("Inactive fixture peer");
        if (!HANDSHAKES.contains(body)) throw new IllegalArgumentException("Unexpected CUI handshake");
        var wire = new RegistryFriendlyByteBuf(Unpooled.buffer(64, 64), player.registryAccess());
        try {
            wire.writeIdentifier(ID);
            wire.writeBytes(body.getBytes(StandardCharsets.US_ASCII));
            var packet = ServerboundCustomPayloadPacket.STREAM_CODEC.decode(wire);
            if (packet.payload() instanceof DiscardedPayload || !ID.equals(packet.payload().type().id())
                    || wire.isReadable()) throw new AssertionError("Missing CUI decoder");
            packet.handle(player.connection);
        } finally {
            wire.release();
        }
    }

    static Feedback.Update capture(ServerPlayer player, ClientboundCustomPayloadPacket packet) {
        if (!ID.equals(packet.payload().type().id())) return null;
        var wire = new RegistryFriendlyByteBuf(Unpooled.buffer(128, 1100), player.registryAccess());
        try {
            ClientboundCustomPayloadPacket.GAMEPLAY_STREAM_CODEC.encode(wire, packet);
            if (!ID.equals(wire.readIdentifier()) || wire.readableBytes() > 1024) {
                throw new AssertionError("Invalid CUI payload");
            }
            byte[] bytes = new byte[wire.readableBytes()];
            wire.readBytes(bytes);
            String text = new String(bytes, StandardCharsets.UTF_8);
            if (!Arrays.equals(bytes, text.getBytes(StandardCharsets.UTF_8))) {
                throw new AssertionError("Invalid CUI UTF-8");
            }
            return new Feedback.Update(player.getGameProfile().name(),
                player.level().dimension().identifier().toString(), "", ID.toString(), text,
                HexFormat.of().formatHex(bytes));
        } finally {
            wire.release();
        }
    }
}
