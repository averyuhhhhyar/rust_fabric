// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.ExperienceOrb;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.TamableAnimal;
import net.minecraft.world.entity.ambient.AmbientCreature;
import net.minecraft.world.entity.animal.Animal;
import net.minecraft.world.entity.animal.fish.WaterAnimal;
import net.minecraft.world.entity.animal.golem.AbstractGolem;
import net.minecraft.world.entity.decoration.ArmorStand;
import net.minecraft.world.entity.decoration.ItemFrame;
import net.minecraft.world.entity.decoration.painting.Painting;
import net.minecraft.world.entity.item.FallingBlockEntity;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.item.PrimedTnt;
import net.minecraft.world.entity.npc.Npc;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.projectile.Projectile;
import net.minecraft.world.entity.vehicle.boat.Boat;
import net.minecraft.world.entity.vehicle.minecart.AbstractMinecart;
import net.minecraft.world.item.trading.Merchant;
import net.minecraft.world.phys.AABB;

/** Single server-thread visit using the same classes as CoreMcEntityProperties. */
public final class EntityRemovals {
    private EntityRemovals() {}

    // WorldEdit treats only Mob instances as living. Category checks are
    // cumulative: enabling animals does not also enable tagged or tame pets.
    private static boolean butcher(Entity entity, int flags) {
        return entity instanceof Mob
            && ((flags & 1) != 0 || !(entity instanceof TamableAnimal pet && pet.isTame()))
            && ((flags & 2) != 0 || !(entity instanceof Npc || entity instanceof Merchant))
            && ((flags & 4) != 0 || !(entity instanceof Animal))
            && ((flags & 8) != 0 || !(entity instanceof AbstractGolem))
            && ((flags & 16) != 0 || !(entity instanceof AmbientCreature))
            && ((flags & 32) != 0 || !entity.hasCustomName())
            && ((flags & 64) != 0 || !(entity instanceof ArmorStand))
            && ((flags & 128) != 0 || !(entity instanceof WaterAnimal));
    }

    private static boolean accepts(Entity entity, String type, int flags) {
        if (entity instanceof Player) return false;
        if (type.equals("mobs")) return butcher(entity, flags);
        // "all" is the union of EntityRemover categories. Other entities
        // (including mobs) must not be removed by this command.
        String category;
        if (entity instanceof Projectile) category = "projectiles";
        else if (entity instanceof ItemEntity) category = "items";
        else if (entity instanceof FallingBlockEntity) category = "fallingblocks";
        else if (entity instanceof Painting) category = "paintings";
        else if (entity instanceof ItemFrame) category = "itemframes";
        else if (entity instanceof Boat) category = "boats";
        else if (entity instanceof AbstractMinecart) category = "minecarts";
        else if (entity instanceof PrimedTnt) category = "tnt";
        else if (entity instanceof ExperienceOrb) category = "xp";
        else return false;
        return type.equals("all") || type.equals(category);
    }

    private static boolean contains(Entity entity, ServerLevel level, int x, int z, double radius) {
        var pos = entity.blockPosition();
        if (pos.getY() < level.getMinY() || pos.getY() > level.getMaxY()) return false;
        double dx = (pos.getX() - (double) x) / (radius + 0.5);
        double dz = (pos.getZ() - (double) z) / (radius + 0.5);
        return dx * dx + dz * dz <= 1;
    }

    public static int remove(ServerLevel level, int x, int z, double radius, boolean everywhere,
                             String type, int flags) {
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
            if (entity.level() == level && accepts(entity, type, flags)) {
                entity.remove(Entity.RemovalReason.KILLED);
                count++;
            }
        }
        return count;
    }
}
