// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.IncompleteRegionException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.coremc.internal.CoreMcWorld;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.internal.cui.ServerCUIHandler;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockTypes;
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
    private BlockVector3 previous;
    private WeakReference<World> previousWorld;
    private long revision;

    // Each connection belongs to its server thread. Different servers can
    // share this class loader, so synchronize the weak index alone. Never
    // hold its lock while reading the world or sending packets.
    private record Marker(WeakReference<ServerLevel> level,
                          WeakReference<ServerPlayer> actor, BlockPos at) {}
    private static final Map<ServerGamePacketListenerImpl, Marker> markers =
            Collections.synchronizedMap(new WeakHashMap<>());

    // Both the packet path and the public BaseBlock adapter use the same anchor and NBT.
    private record Box(int x, int y, int z, int width, int height, int length) {
        BlockPos anchor(double px, double pz, float yaw, float pitch, int minY, int maxY) {
            double xz = Math.cos(Math.toRadians(pitch));
            int ax = (int) (px - (-xz * Math.sin(Math.toRadians(yaw))) * 12);
            int az = (int) (pz - (xz * Math.cos(Math.toRadians(yaw))) * 12);
            int ay = Math.clamp((long) y + 3, minY, maxY);
            if (Math.abs((long) x - ax) > 32 || Math.abs((long) y - ay) > 32
                    || Math.abs((long) z - az) > 32) return null;
            return new BlockPos(ax, ay, az);
        }

        CompoundTag tag(BlockPos at, String name) {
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
            return tag;
        }
    }

    private static Box selection(Player player, World world) {
        var session = WorldEdit.getInstance().getSessionManager().get(player);
        var selected = session.getSelectionWorld();
        // getRegionSelector(otherWorld) would clear the previous corners.
        if (!world.equals(selected)
                || !(session.getRegionSelector(selected) instanceof CuboidRegionSelector cuboid)) return null;
        if (!cuboid.isDefined()) {
            var region = cuboid.getIncompleteRegion();
            var point = region.getPos1() != null ? region.getPos1() : region.getPos2();
            return point == null ? null : new Box(point.x(), point.y(), point.z(), 1, 1, 1);
        }
        try {
            var region = cuboid.getRegion();
            int max = ServerCUIHandler.getMaxServerCuiSize();
            int w = region.getWidth(), h = region.getHeight(), d = region.getLength();
            if (w < 1 || h < 1 || d < 1 || w > max || h > max || d > max) return null;
            var lo = region.getMinimumPoint();
            return new Box(lo.x(), lo.y(), lo.z(), w, h, d);
        } catch (IncompleteRegionException changed) {
            throw new AssertionError("Defined cuboid became incomplete", changed);
        }
    }

    private record Display(BlockPos at, BaseBlock block) {}

    private static Display preview(Player player, World world, Box box) {
        if (box == null) return null;
        var pose = player.getLocation();
        var at = box.anchor(pose.getX(), pose.getZ(), pose.getYaw(), pose.getPitch(),
                world.getMinY(), world.getMaxY());
        if (at == null) return null;
        var tag = NativeNbt.fromMinecraft(box.tag(at, player.getName()));
        return new Display(at, BlockTypes.STRUCTURE_BLOCK.getDefaultState().toBaseBlock(tag));
    }

    public static BaseBlock createStructureBlock(Player player) {
        var world = player.getWorld();
        var marker = preview(player, world, selection(player, world));
        return marker == null ? null : marker.block;
    }

    public void display(Player player, boolean enabled) {
        long generation = ++revision;
        var world = player.getWorld();
        var box = enabled ? selection(player, world) : null;
        if (world instanceof CoreMcWorld core) {
            var owner = player.getFacet(CoreMcPlayer.class);
            if (owner != null) {
                var connectionOwner = owner.getPlayer();
                var level = core.getWorld();
                if (level == connectionOwner.level() && generation == revision) publish(level, connectionOwner, box);
                return;
            }
        }
        var next = preview(player, world, box);
        var at = next == null ? null : BlockVector3.at(next.at.getX(), next.at.getY(), next.at.getZ());
        if (!world.equals(player.getWorld()) || generation != revision) return;
        if (previous != null && !previous.equals(at) && world.equals(previousWorld.get())) {
            var old = previous;
            previous = null;
            player.sendFakeBlock(old, null);
            if (!world.equals(player.getWorld()) || generation != revision) return;
        }
        previous = at;
        previousWorld = at == null ? null : new WeakReference<>(world);
        if (at != null) player.sendFakeBlock(at, next.block);
    }

    public static void update(ServerLevel level, String identity,
                              int x, int y, int z, int width, int height, int length) {
        var server = level.getServer();
        if (!server.isSameThread()) throw new IllegalStateException("Off-thread selection display");
        var player = server.getPlayerList().getPlayer(UUID.fromString(identity));
        if (player != null) publish(level, player, width == 0 ? null : new Box(x, y, z, width, height, length));
    }

    private static boolean active(ServerPlayer player, ServerGamePacketListenerImpl connection, ServerLevel level) {
        return player.connection == connection && connection.getPlayer() == player
                && connection.isAcceptingMessages() && player.level() == level
                && level.getServer().getPlayerList().getPlayer(player.getUUID()) == player;
    }

    private static void publish(ServerLevel level, ServerPlayer player, Box box) {
        var connection = player.connection;
        var current = player.level();
        if (connection == null || !active(player, connection, current)) return;
        var at = box == null || current != level ? null : box.anchor(
                player.getX(), player.getZ(), player.getYRot(), player.getXRot(), level.getMinY(), level.getMaxY());
        var next = at == null ? null : new Marker(new WeakReference<>(level), new WeakReference<>(player), at);
        var old = next == null ? markers.remove(connection) : markers.put(connection, next);
        if (old != null && old.level.get() == current && old.actor.get() == player && !old.at.equals(at)) {
            var previous = old.at;
            var chunk = current.getChunkSource().getChunkNow(previous.getX() >> 4, previous.getZ() >> 4);
            if (chunk != null) {
                connection.send(new ClientboundBlockUpdatePacket(previous, chunk.getBlockState(previous)));
            }
        }
        // A nested update, respawn or world change supersedes this packet pair.
        if (at == null || markers.get(connection) != next || !active(player, connection, level)) return;
        if (level.getChunkSource().getChunkNow(at.getX() >> 4, at.getZ() >> 4) == null) {
            markers.remove(connection, next);
            return;
        }
        var state = Blocks.STRUCTURE_BLOCK.defaultBlockState();
        var display = new StructureBlockEntity(at, state);
        display.setLevel(level);
        var tag = box.tag(at, player.getPlainTextName());
        var payload = ClientboundBlockEntityDataPacket.create(display, (ignored, registry) -> tag);
        connection.send(new ClientboundBlockUpdatePacket(at, state));
        if (markers.get(connection) == next && active(player, connection, level)) connection.send(payload);
    }
}
