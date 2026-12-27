// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.lang.ref.WeakReference;
import java.util.Collections;
import java.util.Map;
import java.util.UUID;
import java.util.WeakHashMap;
import net.minecraft.core.BlockPos;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.network.protocol.game.ClientboundBlockEntityDataPacket;
import net.minecraft.network.protocol.game.ClientboundBlockUpdatePacket;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.ServerGamePacketListenerImpl;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.StructureBlockEntity;

/** Send a temporary selection box to exactly one player. No world writes. */
public final class SelectionOverlay {
    private SelectionOverlay() {}

    // Each connection belongs to its server thread. Different servers can
    // share this class loader, so synchronize the weak index alone. Never
    // hold its lock while reading the world or sending packets.
    private record Marker(WeakReference<ServerLevel> level,
                          WeakReference<ServerPlayer> actor, BlockPos at) {}
    private static final Map<ServerGamePacketListenerImpl, Marker> markers =
            Collections.synchronizedMap(new WeakHashMap<>());

    private static BlockPos anchor(ServerPlayer player, int x, int y, int z) {
        double pitch = Math.toRadians(player.getXRot());
        double yaw = Math.toRadians(player.getYRot());
        double xz = Math.cos(pitch);
        int px = (int) (player.getX() - (-xz * Math.sin(yaw)) * 12);
        int pz = (int) (player.getZ() - (xz * Math.cos(yaw)) * 12);
        int py = Math.clamp((long) y + 3, player.level().getMinY(), player.level().getMaxY());
        if (Math.abs((long) x - px) > 32 || Math.abs((long) y - py) > 32
                || Math.abs((long) z - pz) > 32) {
            return null;
        }
        return new BlockPos(px, py, pz);
    }

    public static void update(ServerLevel level, String identity,
                              int x, int y, int z, int width, int height, int length) {
        var server = level.getServer();
        if (!server.isSameThread()) throw new IllegalStateException("Off-thread selection display");
        var player = server.getPlayerList().getPlayer(UUID.fromString(identity));
        if (player == null || player.connection == null) return;
        var connection = player.connection;
        var old = markers.remove(connection);
        if (!connection.isAcceptingMessages() || connection.getPlayer() != player) return;
        // A redirected command may have resolved a different level. Restore
        // an existing marker only in the very same client world.
        var current = player.level();
        BlockPos at = width == 0 || current != level ? null : anchor(player, x, y, z);
        if (old != null && old.level.get() == current && old.actor.get() == player
                && !old.at.equals(at)) {
            var previous = old.at;
            var chunk = current.getChunkSource().getChunkNow(previous.getX() >> 4, previous.getZ() >> 4);
            if (chunk != null) {
                connection.send(new ClientboundBlockUpdatePacket(previous, chunk.getBlockState(previous)));
            }
        }
        if (at == null || level.getChunkSource().getChunkNow(at.getX() >> 4, at.getZ() >> 4) == null) {
            return;
        }

        String name = player.getPlainTextName();
        var tag = new CompoundTag();
        tag.putString("name", "worldedit:" + name);
        tag.putString("author", name);
        tag.putString("metadata", "");
        tag.putInt("x", at.getX());
        tag.putInt("y", at.getY());
        tag.putInt("z", at.getZ());
        tag.putInt("posX", x - at.getX());
        tag.putInt("posY", y - at.getY());
        tag.putInt("posZ", z - at.getZ());
        tag.putInt("sizeX", width);
        tag.putInt("sizeY", height);
        tag.putInt("sizeZ", length);
        tag.putString("rotation", "NONE");
        tag.putString("mirror", "NONE");
        tag.putString("mode", "SAVE");
        tag.putBoolean("ignoreEntities", true);
        tag.putBoolean("showboundingbox", true);
        tag.putString("id", "minecraft:structure_block");
        var state = Blocks.STRUCTURE_BLOCK.defaultBlockState();
        var display = new StructureBlockEntity(at, state);
        display.setLevel(level); // Only supply registry access for packet encoding.
        var payload = ClientboundBlockEntityDataPacket.create(display, (ignored, registry) -> tag);
        connection.send(new ClientboundBlockUpdatePacket(at, state));
        connection.send(payload);
        markers.put(connection, new Marker(new WeakReference<>(level), new WeakReference<>(player), at));
    }
}
