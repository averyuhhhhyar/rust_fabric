// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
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

    // A complete non-player group belongs to its selected root, even if
    // a passenger sits beyond the clipboard bounds. Reject before save()
    // could serialize a player, and bound recursion separately from bytes.
    private static boolean collect(ServerLevel world, Entity entity, ArrayList<Entity> members, int depth) {
        if (depth > 32 || members.size() == MAX_COUNT || !eligible(entity) || entity.level() != world)
            return false;
        members.add(entity);
        for (var rider : entity.getPassengers()) {
            if (rider.getVehicle() != entity || !collect(world, rider, members, depth + 1)) return false;
        }
        return true;
    }

    private static boolean matches(ServerLevel world, Entity entity, CompoundTag tag, int depth) {
        if (depth > 32 || !eligible(entity) || entity.level() != world) return false;
        var riders = entity.getPassengers();
        var children = tag.getList("Passengers").orElse(null);
        if (children == null) return riders.isEmpty() && !tag.contains("Passengers");
        if (children.size() != riders.size()) return false;
        for (int i = 0; i < riders.size(); i++) {
            var child = children.getCompoundOrEmpty(i);
            var rider = riders.get(i);
            var id = world.registryAccess().lookupOrThrow(Registries.ENTITY_TYPE).getKey(rider.getType());
            if (rider.getVehicle() != entity || id == null || !id.equals(Identifier.tryParse(child.getStringOr("id", "")))
                    || !matches(world, rider, child, depth + 1)) return false;
        }
        return true;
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
        var group = new ArrayList<Entity>();
        int count = 0;
        for (var entity : candidates) {
            if (!eligible(entity) || entity.level() != world || entity.isPassenger()) continue;
            bytes.reset();
            group.clear();
            boolean supported = !entity.isVehicle() || collect(world, entity, group, 0);
            if (supported) {
                var output = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, world.registryAccess());
                if (!entity.save(output)) {
                    if (group.isEmpty()) continue;
                    supported = false;
                } else {
                    var saved = output.buildResult();
                    var type = world.registryAccess().lookupOrThrow(Registries.ENTITY_TYPE).getKey(entity.getType());
                    supported = type != null && !entity.isPassenger() && matches(world, entity, saved, 0)
                            && entity.isVehicle() == !group.isEmpty();
                    if (supported) {
                        saved.putString("id", type.toString());
                        try {
                            NbtIo.write(saved, tag);
                        } catch (IllegalArgumentException tooLarge) {
                            return null;
                        }
                    }
                }
            }
            count += Math.max(1, group.size());
            if (count > MAX_COUNT || bytes.size() > BUDGET - data.size() - (group.isEmpty() ? 56 : 60)) return null;
            identity(out, entity);
            out.writeDouble(entity.getX());
            out.writeDouble(entity.getY());
            out.writeDouble(entity.getZ());
            out.writeFloat(entity.getYRot());
            out.writeFloat(entity.getXRot());
            // Only Rust knows whether this position is inside the exact selection.
            if (supported && !group.isEmpty()) out.writeInt(-group.size());
            out.writeInt(supported ? bytes.size() : -1);
            bytes.writeTo(out);
        }
        return data.toByteArray();
    }

    /**
     * Resolve the sanitized snapshot's distinct registry keys once on the
     * destination server. Deliberately do not construct or insert entities
     * here. Return the failing one-based registry row or -1 for bounds.
     */
    public static int preflight(ServerLevel world, String registry, int[] positions) {
        check(world);
        if (positions.length % 3 != 0 || positions.length > MAX_COUNT * 3
                || registry.isEmpty() || registry.length() > MAX_COUNT * 2 * 142) return -2;
        for (int i = 0; i < positions.length; i += 3) {
            if (!world.isInWorldBounds(new BlockPos(positions[i], positions[i + 1], positions[i + 2]))) return -1;
        }
        var entities = world.registryAccess().lookupOrThrow(Registries.ENTITY_TYPE);
        var items = world.registryAccess().lookupOrThrow(Registries.ITEM);
        var blocks = world.registryAccess().lookupOrThrow(Registries.BLOCK);
        int row = 0;
        for (String entry : registry.split("\n", -1)) {
            if (++row > MAX_COUNT * 2 || entry.length() < 2) return -2;
            // sNN rows carry the largest count in a plain shulker slot.
            int count = 0;
            if (entry.charAt(0) == 's') {
                if (entry.length() < 4) return row;
                int tens = entry.charAt(1) - '0', units = entry.charAt(2) - '0';
                if (tens < 0 || tens > 9 || units < 0 || units > 9) return row;
                count = tens * 10 + units;
                if (count == 0) return row;
            }
            var key = Identifier.tryParse(entry.substring(count == 0 ? 1 : 3));
            if (key == null || !key.getNamespace().equals("minecraft")) return row;
            if (entry.charAt(0) == 'i' || count != 0) {
                var item = items.getOptional(key).orElse(null);
                if (item == null || !item.isEnabled(world.enabledFeatures()) || key.getPath().equals("air")) return row;
                if (count != 0 && (!item.canFitInsideContainerItems() || count > item.getDefaultMaxStackSize())) {
                    return row;
                }
                continue;
            }
            if (entry.charAt(0) == 'v') {
                if (world.registryAccess().lookupOrThrow(Registries.VILLAGER_TYPE).getOptional(key).isEmpty()) return row;
                continue;
            }
            if (entry.charAt(0) == 'p') {
                if (world.registryAccess().lookupOrThrow(Registries.VILLAGER_PROFESSION).getOptional(key).isEmpty()) return row;
                continue;
            }
            if (entry.charAt(0) == 'b') {
                var block = blocks.getOptional(key).orElse(null);
                if (block == null || !block.isEnabled(world.enabledFeatures())) return row;
                continue;
            }
            var type = entities.getOptional(key).orElse(null);
            if (type == null || type == EntityTypes.PLAYER || !type.canSerialize()
                    || !type.isEnabled(world.enabledFeatures())) return row;
            char category = switch (type.getCategory()) {
                case CREATURE, AMBIENT, AXOLOTLS, UNDERGROUND_WATER_CREATURE, WATER_CREATURE, WATER_AMBIENT -> 'e';
                case MISC -> 'd';
                case MONSTER -> 'm';
                default -> 0;
            };
            if (category != entry.charAt(0)) return row;
        }
        return 0;
    }

    // Copy the same transient fields as WorldEdit's removal list. A copy
    // and every replay have fresh identities.
    private static final String[] TRANSIENT = {
        "UUIDLeast", "UUIDMost", "UUID", "WorldUUIDLeast", "WorldUUIDMost",
        "PersistentIDMSB", "PersistentIDLSB"
    };

    private static int stripIdentities(CompoundTag tag, int depth) throws IOException {
        if (depth > 32 || tag.getStringOr("id", "").isEmpty()) throw new IOException("Invalid passenger tree");
        for (var key : TRANSIENT) tag.remove(key);
        int count = 1;
        if (tag.contains("Passengers")) {
            var children = tag.getList("Passengers").orElseThrow(() -> new IOException("Invalid passengers"));
            for (int i = 0; i < children.size(); i++) {
                count += stripIdentities(children.getCompoundOrEmpty(i), depth + 1);
                if (count > MAX_COUNT) throw new IOException("Too many passengers");
            }
        }
        return count;
    }

    private static int add(ServerLevel world, DataInputStream in, NbtAccounter quota,
                           ArrayList<Entity> group, int remaining) throws IOException {
        double x = in.readDouble(), y = in.readDouble(), z = in.readDouble();
        float yaw = in.readFloat(), pitch = in.readFloat();
        if (!Double.isFinite(x) || !Double.isFinite(y) || !Double.isFinite(z)
                || !Float.isFinite(yaw) || !Float.isFinite(pitch))
            throw new IOException("Invalid entity position");
        int size = in.readInt();
        int expected = 1;
        if (size < -1) {
            if (size < -remaining) throw new IOException("Too many clipboard passengers");
            expected = -size;
            size = in.readInt();
        }
        if (size <= 0 || size > in.available()) throw new IOException("Invalid clipboard entity length");
        int start = in.available();
        var tag = NbtIo.read(in, quota);
        if (start - in.available() != size) throw new IOException("Unexpected entity data");
        if (!world.isInWorldBounds(BlockPos.containing(x, y, z))) return 0;
        if (stripIdentities(tag, 0) != expected) throw new IOException("Invalid clipboard group size");
        var registry = world.registryAccess().lookupOrThrow(Registries.ENTITY_TYPE);
        var type = registry.getOptional(Identifier.parse(tag.getStringOr("id", ""))).orElse(null);
        if (type == null || type == EntityTypes.PLAYER) return 0;
        var created = load(world, type, tag, x, y, z, yaw, pitch);
        if (created == null || created.isPassenger() || !collect(world, created, group, 0)
                || group.size() != expected) return 0;
        // Keep the handles of *all* generated objects before insertion. A mod
        // callback may abort the operation after registering just the root.
        boolean reported;
        try {
            reported = world.tryAddFreshEntityWithPassengers(created);
        } catch (RuntimeException failure) {
            System.getLogger(ClipboardEntities.class.getName()).log(System.Logger.Level.ERROR,
                    "Clipboard entity creation interrupted", failure);
            reported = false;
        }
        int present = 0;
        for (var entity : group) {
            if (world.getEntity(entity.getId()) == entity) present++;
        }
        if (present == 0) return 0;
        return reported && present == expected ? 1 : 2;
    }

    private static Entity load(ServerLevel world, EntityType<?> type, CompoundTag tag,
                               double x, double y, double z, float yaw, float pitch) {
        return EntityType.loadEntityRecursive(type, tag, world, EntitySpawnReason.COMMAND, loaded -> {
            loaded.absSnapTo(x, y, z, yaw, pitch);
            return loaded;
        });
    }

    /** Typed extent copies can remove their source on success. Confirm every destination first. */
    public static Entity create(ServerLevel world, EntityType<?> type, CompoundTag tag,
                                double x, double y, double z, float yaw, float pitch) {
        check(world);
        if (type == EntityTypes.PLAYER) return null;
        var root = load(world, type, tag, x, y, z, yaw, pitch);
        return root != null && insert(world, root, tag) ? root : null;
    }

    // Only for freshly loaded entities. Minecraft can silently omit an invalid
    // passenger during load, and tryAdd checks UUIDs but ignores individual
    // insertion failures. Unlike command history, a failed API call keeps no
    // ledger, so clean up only the captured objects before returning failure.
    static boolean insert(ServerLevel world, Entity root, CompoundTag tag) {
        var group = new ArrayList<Entity>();
        if (root.isPassenger() || !collect(world, root, group, 0) || !matches(world, root, tag, 0)) return false;
        for (var member : group) if (world.getEntity(member.getId()) == member) return false;
        RuntimeException failure = null;
        try {
            if (world.tryAddFreshEntityWithPassengers(root) && !root.isPassenger()
                    && confirmed(world, group) && matches(world, root, tag, 0)) return true;
        } catch (RuntimeException interrupted) {
            failure = interrupted;
        }
        for (int i = group.size() - 1; i >= 0; i--) {
            var member = group.get(i);
            try {
                if (!eligible(member) || member.level() != world || !linkedOnlyTo(member, group)) continue;
                var byId = world.getEntity(member.getId());
                var byUuid = world.getEntity(member.getUUID());
                if ((byId == null || byId == member) && (byUuid == null || byUuid == member)) member.discard();
            } catch (RuntimeException cleanup) {
                // Do not strand the rest of the group or mask the insertion failure.
                if (failure == null) failure = cleanup;
                else if (cleanup != failure) failure.addSuppressed(cleanup);
            }
        }
        if (failure != null) throw failure;
        return false;
    }

    private static boolean confirmed(ServerLevel world, List<Entity> group) {
        for (var member : group) {
            if (!owned(world, member, group) || world.getEntity(member.getUUID()) != member) return false;
        }
        return true;
    }

    private static boolean contains(List<Entity> members, Entity value) {
        for (var member : members) if (member == value) return true;
        return false;
    }

    private static boolean owned(ServerLevel world, Entity entity, List<Entity> members) {
        return eligible(entity) && entity.level() == world && world.getEntity(entity.getId()) == entity
                && linkedOnlyTo(entity, members);
    }

    private static boolean linkedOnlyTo(Entity entity, List<Entity> members) {
        if (entity.isPassenger() && !contains(members, entity.getVehicle())) return false;
        for (var rider : entity.getPassengers()) if (!contains(members, rider)) return false;
        return true;
    }

    private static boolean remove(ServerLevel world, DataInputStream in, DataOutputStream out,
                                  ArrayList<Entity> members, int remaining) throws IOException {
        int count = 1 + in.readUnsignedShort();
        if (count > remaining) throw new IOException("Too many clipboard identities");
        int root = 0;
        UUID uuid = null;
        for (int i = 0; i < count; i++) {
            int id = in.readInt();
            var expected = new UUID(in.readLong(), in.readLong());
            if (i == 0) {
                root = id;
                uuid = expected;
            }
            var target = world.getEntity(id);
            if (target != null && target.getUUID().equals(expected)) members.add(target);
        }
        // Check the entire connected set before touching even one passenger.
        // Never detach a new rider or one now mounted on an unrelated vehicle.
        for (var target : members) if (!owned(world, target, members)) return false;
        int status = members.isEmpty() ? 0 : 1;
        for (int i = members.size() - 1; i >= 0; i--) {
            var target = members.get(i);
            if (!owned(world, target, members) || target.isVehicle()) return false;
            try {
                target.remove(Entity.RemovalReason.KILLED);
            } catch (RuntimeException failure) {
                // A mod may throw after the final removal. Acknowledge this
                // row for undo, but never claim an incomplete passenger group.
                if (i != 0 || target.getRemovalReason() != Entity.RemovalReason.KILLED
                        || world.getEntity(target.getId()) == target) throw failure;
                System.getLogger(ClipboardEntities.class.getName()).log(System.Logger.Level.ERROR,
                        "Clipboard entity removal interrupted after completion", failure);
                status = 2;
            }
            if (!target.isRemoved()) return false;
        }
        out.writeByte(status);
        if (!members.isEmpty()) {
            out.writeInt(root);
            out.writeLong(uuid.getMostSignificantBits());
            out.writeLong(uuid.getLeastSignificantBits());
        }
        return status != 2;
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
        var members = new ArrayList<Entity>();
        try {
            int remaining = MAX_COUNT;
            while (in.available() > 0 && remaining > 0) {
                members.clear();
                if (spawn) {
                    int status = add(world, in, quota, members, remaining);
                    out.writeByte(status);
                    if (status != 0) for (var entity : members) identity(out, entity);
                    if (status == 2) break;
                } else if (!remove(world, in, out, members, remaining)) {
                    break;
                }
                remaining -= Math.max(1, members.size());
            }
        } catch (IOException | RuntimeException failure) {
            System.getLogger(ClipboardEntities.class.getName()).log(System.Logger.Level.ERROR,
                    "Clipboard entity batch interrupted", failure);
        }
        return result.toByteArray();
    }
}
