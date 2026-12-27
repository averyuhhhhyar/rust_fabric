// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.UUID;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtAccounter;
import net.minecraft.nbt.NbtIo;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.util.ProblemReporter;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.EntityTypes;
import net.minecraft.world.entity.boss.enderdragon.EnderDragonPart;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.entity.EntityTypeTest;
import net.minecraft.world.level.storage.TagValueOutput;
import net.minecraft.world.phys.AABB;

/** CoreMcEntity and CoreMcWorld operations on detached, local snapshots. */
public final class ClipboardEntities {
    private ClipboardEntities() {}

    private static final int MAX_COUNT = 1024;
    private static final int BUDGET = 4 * 1024 * 1024;

    // Reject an oversized custom entity while serializing it, before a
    // single mod-provided tag can expand the transfer buffer past the cap.
    private static final class LimitedData extends ByteArrayOutputStream {
        @Override public void write(int value) {
            if (count == BUDGET) throw new IllegalArgumentException("Clipboard entity too large");
            super.write(value);
        }
        @Override public void write(byte[] data, int off, int length) {
            if (length > BUDGET - count) throw new IllegalArgumentException("Clipboard entity too large");
            super.write(data, off, length);
        }
    }

    private static void check(ServerLevel world) {
        var server = world.getServer();
        if (!server.isSameThread() || server.getLevel(world.dimension()) != world)
            throw new IllegalStateException("Inactive clipboard entity level");
    }

    private static boolean eligible(Entity entity) {
        return !entity.isRemoved() && !(entity instanceof Player || entity instanceof EnderDragonPart);
    }

    private static void identity(DataOutputStream out, Entity entity) throws IOException {
        out.writeInt(entity.getId());
        out.writeLong(entity.getUUID().getMostSignificantBits());
        out.writeLong(entity.getUUID().getLeastSignificantBits());
    }

    public static byte[] capture(ServerLevel world, int[] box) throws IOException {
        check(world);
        if (box.length != 6) throw new IllegalArgumentException("Invalid bounds");
        var bounds = new AABB(box[0], box[1], box[2], box[3] + 1.0, box[4] + 1.0, box[5] + 1.0);
        var candidates = new ArrayList<Entity>();
        world.getEntities(EntityTypeTest.forClass(Entity.class), bounds, entity -> eligible(entity)
                && bounds.contains(entity.position()), candidates, MAX_COUNT + 1);
        if (candidates.size() > MAX_COUNT) return null;
        var data = new ByteArrayOutputStream();
        var out = new DataOutputStream(data);
        var bytes = new LimitedData();
        var tag = new DataOutputStream(bytes);
        for (var entity : candidates) {
            if (!eligible(entity) || entity.level() != world || entity.isPassenger()) continue;
            bytes.reset();
            // A mounted group has more identities than the one tracked by a
            // history row. Do not serialize it or touch passengers, even players.
            boolean mounted = entity.isVehicle();
            if (!mounted) {
                var output = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, world.registryAccess());
                if (!entity.save(output)) continue;
                var saved = output.buildResult();
                mounted = entity.isVehicle() || entity.isPassenger() || saved.contains("Passengers");
                if (!mounted) {
                    var type = world.registryAccess().lookupOrThrow(Registries.ENTITY_TYPE).getKey(entity.getType());
                    if (type == null) continue;
                    saved.putString("id", type.toString());
                    try {
                        NbtIo.write(saved, tag);
                    } catch (IllegalArgumentException tooLarge) {
                        return null;
                    }
                }
            }
            if (bytes.size() > BUDGET - data.size() - 56) return null;
            identity(out, entity);
            out.writeDouble(entity.getX());
            out.writeDouble(entity.getY());
            out.writeDouble(entity.getZ());
            out.writeFloat(entity.getYRot());
            out.writeFloat(entity.getXRot());
            // Only Rust knows whether this position is inside the exact selection.
            out.writeInt(mounted ? -1 : bytes.size());
            bytes.writeTo(out);
        }
        return data.toByteArray();
    }

    // Copy the same transient fields as WorldEdit's removal list. A copy
    // and every replay have fresh identities.
    private static final String[] TRANSIENT = {
        "UUIDLeast", "UUIDMost", "UUID", "WorldUUIDLeast", "WorldUUIDMost",
        "PersistentIDMSB", "PersistentIDLSB"
    };

    private static Entity add(ServerLevel world, DataInputStream in, NbtAccounter quota) throws IOException {
        double x = in.readDouble(), y = in.readDouble(), z = in.readDouble();
        float yaw = in.readFloat(), pitch = in.readFloat();
        if (!Double.isFinite(x) || !Double.isFinite(y) || !Double.isFinite(z)
                || !Float.isFinite(yaw) || !Float.isFinite(pitch))
            throw new IOException("Invalid entity position");
        int size = in.readInt();
        if (size <= 0 || size > in.available()) throw new IOException("Invalid clipboard entity length");
        int start = in.available();
        var tag = NbtIo.read(in, quota);
        if (start - in.available() != size) throw new IOException("Unexpected entity data");
        if (!world.isInWorldBounds(BlockPos.containing(x, y, z))) return null;
        if (tag.contains("Passengers")) throw new IOException("Unexpected clipboard passengers");
        for (var key : TRANSIENT) tag.remove(key);
        var registry = world.registryAccess().lookupOrThrow(Registries.ENTITY_TYPE);
        var type = registry.getOptional(Identifier.parse(tag.getStringOr("id", ""))).orElse(null);
        if (type == null || type == EntityTypes.PLAYER) return null;
        var created = EntityType.loadEntityRecursive(type, tag, world, EntitySpawnReason.COMMAND, loaded -> {
            loaded.absSnapTo(x, y, z, yaw, pitch);
            return loaded;
        });
        if (created == null || !eligible(created) || created.isVehicle() || created.isPassenger()
                || !world.tryAddFreshEntityWithPassengers(created))
            return null;
        return world.getEntity(created.getId()) == created ? created : null;
    }

    private static Entity removalTarget(ServerLevel world, DataInputStream in) throws IOException {
        int id = in.readInt();
        UUID expected = new UUID(in.readLong(), in.readLong());
        var target = world.getEntity(id);
        if (target == null || !eligible(target) || target.level() != world || !target.getUUID().equals(expected))
            return null;
        return target;
    }

    /**
     * Confirm completed rows in order. A short reply leaves a completed
     * prefix for history even if a later mod callback failed.
     */
    public static byte[] change(ServerLevel world, boolean spawn, byte[] payload) throws IOException {
        check(world);
        if (payload.length > BUDGET) throw new IOException("Oversized clipboard entity transfer");
        var in = new DataInputStream(new ByteArrayInputStream(payload));
        var quota = NbtAccounter.create(4L * BUDGET);
        var result = new ByteArrayOutputStream();
        var out = new DataOutputStream(result);
        try {
            for (int i = 0; in.available() > 0 && i < MAX_COUNT; i++) {
                var changed = spawn ? add(world, in, quota) : removalTarget(world, in);
                if (!spawn && changed != null) {
                    // A new rider can appear between paste and undo. A short
                    // reply retains the handle for retry after dismount.
                    if (changed.isVehicle() || changed.isPassenger()) break;
                    changed.remove(Entity.RemovalReason.KILLED);
                    if (!changed.isRemoved()) break;
                }
                out.writeBoolean(changed != null);
                if (changed != null) identity(out, changed);
            }
        } catch (IOException | RuntimeException failure) {
            System.getLogger(ClipboardEntities.class.getName()).log(System.Logger.Level.ERROR,
                    "Clipboard entity batch interrupted", failure);
        }
        return result.toByteArray();
    }
}
