// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BlockCategories;
import com.sk89q.worldedit.world.block.BlockTypes;

/** Owns a single synchronous navigation call, including any reentrant world callbacks. */
public final class ActorColumn {
    private final Player actor;
    private final Extent extent;
    private final int x;
    private final int z;
    private final boolean glass;

    private ActorColumn(Player actor, Extent extent, int x, int z, boolean glass) {
        this.actor = actor;
        this.extent = extent;
        this.x = x;
        this.z = z;
        this.glass = glass;
    }

    public static void search(Player actor, Location position, boolean down) {
        var world = position.getExtent();
        int min = world.getMinimumPoint().y();
        int limit = down ? min : world.getMaximumPoint().y();
        int x = position.getBlockX();
        int first = Math.max(min, position.getBlockY());
        var column = new ActorColumn(actor, world, x, position.getBlockZ(), false);
        int height = WorldEdit.getInstance().getConfiguration().defaultVerticalHeight;
        ActorMovement.scan(column, down ? 1 : 0, first, limit, first, height);
    }

    public static boolean level(Player actor, boolean down) {
        var world = actor.getWorld();
        var position = actor.getBlockLocation();
        int x = position.getBlockX();
        int first = Math.max(world.getMinY(), position.getBlockY() + (down ? -1 : 1));
        var column = new ActorColumn(actor, world, x, position.getBlockZ(), false);
        int height = WorldEdit.getInstance().getConfiguration().defaultVerticalHeight;
        int limit = down ? world.getMinY() : world.getMaxY();
        return ActorMovement.scan(column, down ? 3 : 2, first, limit, first, height);
    }

    public static boolean rise(Player actor, boolean ceiling, int amount, boolean glass) {
        var world = actor.getWorld();
        var position = actor.getBlockLocation();
        int x = position.getBlockX();
        int initial = Math.max(world.getMinY(), position.getBlockY());
        int first = Math.max(world.getMinY(), position.getBlockY() + (ceiling ? 2 : 1));
        var column = new ActorColumn(actor, world, x, position.getBlockZ(), glass);
        if (ceiling) {
            // A rejected ceiling search never asks for the platform configuration.
            if (!world.getBlock(column.at(first)).getBlockType().getMaterial().isAir()) return false;
            int height = WorldEdit.getInstance().getConfiguration().defaultVerticalHeight;
            return ActorMovement.scan(column, 4, first, Math.min(world.getMaxY(), first + height), initial, amount);
        }
        return ActorMovement.scan(column, 5, first, world.getMaxY(), initial, amount);
    }

    private BlockVector3 at(int y) { return BlockVector3.at(x, y, z); }

    // Matches command/navigation/actor.rs. Only level changes resolve the actor's
    // world again between the head, feet and floor queries.
    public static boolean query(Object owner, int action, int y) {
        var column = (ActorColumn) owner;
        var actor = column.actor;
        return switch (action) {
            case 0 -> column.extent.getBlock(column.at(y)).getBlockType().getMaterial().isSolid();
            case 1 -> {
                var type = actor.getWorld().getBlock(column.at(y)).getBlockType();
                yield type.getMaterial().isSolid() || type == BlockTypes.LAVA || BlockCategories.FIRE.contains(type);
            }
            case 2 -> actor.getWorld().getBlock(column.at(y)).getBlockType().getMaterial().isSolid();
            case 3 -> actor.trySetPosition(Vector3.at(column.x + 0.5, y, column.z + 0.5));
            case 4 -> {
                actor.floatAt(column.x, y, column.z, column.glass);
                yield true;
            }
            case 5 -> y <= ((World) column.extent).getMaxY() + 2;
            default -> throw new IllegalArgumentException("Unknown navigation action");
        };
    }
}
