// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.command.util.EntityFilterBridge;
import com.sk89q.worldedit.coremc.internal.CoreMcEntityProperties;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.phys.AABB;

/** Single server-thread visit using the same classes as CoreMcEntityProperties. */
public final class EntityRemovals {
    private EntityRemovals() {}

    private static boolean contains(Entity entity, ServerLevel level, int x, int z, double radius) {
        var pos = entity.blockPosition();
        if (pos.getY() < level.getMinY() || pos.getY() > level.getMaxY()) return false;
        double dx = (pos.getX() - (double) x) / (radius + 0.5);
        double dz = (pos.getZ() - (double) z) / (radius + 0.5);
        return dx * dx + dz * dz <= 1;
    }

    public static int remove(ServerLevel level, int x, int z, double radius, boolean everywhere, int plan) {
        if (!level.getServer().isSameThread()) throw new IllegalStateException("Off-thread entity edit");
        // Snapshot candidates before removal, so callbacks cannot invalidate
        // the world's entity iterator. Never scan unloaded chunks.
        List<Entity> candidates;
        if (everywhere) {
            candidates = new ArrayList<>();
            level.getAllEntities().forEach(candidates::add);
        } else {
            var box = new AABB(Math.floor(x - radius), level.getMinY(), Math.floor(z - radius),
                Math.floor(x + radius) + 1, level.getMaxY() + 1, Math.floor(z + radius) + 1);
            if (Math.abs(radius) <= 512) {
                candidates = level.getEntities((Entity) null, box, e -> contains(e, level, x, z, radius));
            } else {
                // An extreme requested radius must not cause an extent-sized
                // search through the chunk index.
                candidates = new ArrayList<>();
                for (var entity : level.getAllEntities()) {
                    if (entity.getBoundingBox().intersects(box) && contains(entity, level, x, z, radius)) {
                        candidates.add(entity);
                    }
                }
            }
        }
        int count = 0;
        for (Entity entity : candidates) {
            if (entity.level() == level && EntityFilterBridge.matches(new CoreMcEntityProperties(entity), plan)) {
                entity.remove(Entity.RemovalReason.KILLED);
                count++;
            }
        }
        return count;
    }
}
