package dev.rustfabric.worldedit;

import com.mojang.authlib.GameProfile;
import io.netty.channel.embedded.EmbeddedChannel;
import io.netty.util.ReferenceCountUtil;
import java.nio.charset.StandardCharsets;
import java.util.Optional;
import java.util.UUID;
import net.minecraft.network.Connection;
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
        channel.runPendingTasks();
        channel.flush();
        Object packet;
        while ((packet = channel.readOutbound()) != null) {
            try {
                if (packet instanceof ClientboundPlayerPositionPacket position) {
                    player.connection.handleAcceptTeleportPacket(new ServerboundAcceptTeleportationPacket(
                        position.id(), player.getX(), player.getY(), player.getZ(), player.getYRot(), player.getXRot()));
                }
            } finally {
                ReferenceCountUtil.release(packet);
            }
        }
    }

    @Override
    public void close() {
        var players = player.level().getServer().getPlayerList();
        players.remove(player);
        if (operator) players.deop(player.nameAndId());
        drain();
        channel.finishAndReleaseAll();
    }
}
