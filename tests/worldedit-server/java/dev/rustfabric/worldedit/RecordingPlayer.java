package dev.rustfabric.worldedit;

import com.mojang.authlib.GameProfile;
import io.netty.channel.embedded.EmbeddedChannel;
import io.netty.util.ReferenceCountUtil;
import java.nio.charset.StandardCharsets;
import java.util.Optional;
import java.util.UUID;
import net.minecraft.network.Connection;
import net.minecraft.network.DisconnectionDetails;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.game.ClientboundPlayerPositionPacket;
import net.minecraft.network.protocol.game.ServerboundAcceptTeleportationPacket;
import net.minecraft.network.protocol.game.ServerboundPlayerLoadedPacket;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.server.permissions.LevelBasedPermissionSet;

/** An ordinary server player connected over the same in-memory transport as Mojang's GameTests. */
final class RecordingPlayer implements AutoCloseable {
    final ServerPlayer player;
    private final EmbeddedChannel channel;
    private final boolean operator;

    RecordingPlayer(ServerLevel level, String name, boolean operator) {
        this.operator = operator;
        var uuid = UUID.nameUUIDFromBytes(("test-" + name).getBytes(StandardCharsets.UTF_8));
        var cookie = CommonListenerCookie.createInitial(new GameProfile(uuid, name), false);
        player = new ServerPlayer(level.getServer(), level, cookie.gameProfile(), cookie.clientInformation());
        var players = level.getServer().getPlayerList();
        if (operator) {
            players.op(player.nameAndId(), Optional.of(LevelBasedPermissionSet.OWNER), Optional.empty());
        }
        var wire = new Connection(PacketFlow.SERVERBOUND);
        channel = new EmbeddedChannel(wire);
        players.placeNewPlayer(wire, player, cookie);
        player.setNoGravity(true);
        // Finish login before placing the test player. The packet listener
        // rejects interactions while a teleport or world load is pending.
        drain();
        player.connection.handleAcceptPlayerLoad(new ServerboundPlayerLoadedPacket());
        home();
    }

    void home() {
        player.snapTo(32.5, 160, 32.5);
        player.setXRot(0);
        player.setYRot(0);
    }

    void drain() {
        // During a server tick Minecraft can batch packet writes. This in-memory
        // peer may leave before vanilla resumes flushing the player list.
        // Acknowledging a position can enqueue a correction. Drain each finite
        // batch first and accept only the last teleport, as it supersedes older IDs.
        for (int round = 0; round < 4; round++) {
            channel.runPendingTasks();
            channel.flush();
            int count = channel.outboundMessages().size();
            int latest = -1;
            for (int i = 0; i < count; i++) {
                Object packet = channel.readOutbound();
                try {
                    if (packet instanceof ClientboundPlayerPositionPacket position) latest = position.id();
                } finally {
                    ReferenceCountUtil.release(packet);
                }
            }
            if (latest == -1) return;
            // An embedded channel has no network tick. Use the same authoritative
            // position baseline that the server listener refreshes before processing
            // movement on the next tick. Never acknowledge a client-chosen position.
            player.connection.resetPosition();
            player.connection.handleAcceptTeleportPacket(new ServerboundAcceptTeleportationPacket(
                latest, player.getX(), player.getY(), player.getZ(), player.getYRot(), player.getXRot()));
        }
        throw new IllegalStateException("Embedded player received repeated teleport corrections");
    }

    void disconnectForReplacement() {
        var players = player.level().getServer().getPlayerList();
        if (players.getPlayer(player.getUUID()) != player) throw new AssertionError("Inactive fixture peer");
        try {
            player.connection.onDisconnect(new DisconnectionDetails(Component.literal("Fixture reconnect")));
            if (players.getPlayer(player.getUUID()) != null) throw new AssertionError("Still connected");
        } finally {
            release();
        }
    }

    @Override
    public void close() {
        player.level().getServer().getPlayerList().remove(player);
        release();
    }

    private void release() {
        try {
            if (operator) player.level().getServer().getPlayerList().deop(player.nameAndId());
            drain();
        } finally {
            channel.finishAndReleaseAll();
        }
    }
}
