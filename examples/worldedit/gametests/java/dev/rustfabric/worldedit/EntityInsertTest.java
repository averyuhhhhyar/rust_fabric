// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.function.entity.ExtentEntityCopy;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.Identity;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.entity.EntityTypes;
import java.util.UUID;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.ListTag;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.decoration.ArmorStand;

public final class EntityInsertTest {
    private EntityInsertTest() {}

    public static void run(GameTestHelper test, World world) throws Exception {
        var pos = test.absolutePos(new BlockPos(2, 4, 2));
        var level = test.getLevel();
        // An invalid child can be skipped by the native entity loader.
        // The typed copy must leave the source and the destination untouched.
        String marker = "rf_insert_" + UUID.randomUUID();
        var passenger = new CompoundTag();
        passenger.putString("id", "minecraft:player");
        var children = new ListTag();
        children.add(passenger);
        var tag = new CompoundTag();
        tag.put("Passengers", children);
        var tags = new ListTag();
        tags.add(net.minecraft.nbt.StringTag.valueOf(marker));
        tag.put("Tags", tags);
        var clip = new BlockArrayClipboard(new CuboidRegion(BlockVector3.ZERO, BlockVector3.ONE));
        var state = new BaseEntity(EntityTypes.ARMOR_STAND, LazyReference.computed(NativeNbt.fromMinecraft(tag)));
        var entity = clip.createEntity(new Location(clip, 0.5, 0, 0.5), state);
        var copy = new ExtentEntityCopy(Vector3.ZERO, world, Vector3.at(pos.getX(), pos.getY(), pos.getZ()), new Identity());
        copy.setRemoving(true);
        try {
            test.assertTrue(!copy.apply(entity) && clip.getEntities().contains(entity), "Lost incomplete copy source");
            for (var loaded : level.getAllEntities()) {
                test.assertTrue(!loaded.entityTags().contains(marker), "Partial destination from incomplete NBT");
            }
            passenger.putString("id", "armor_stand");
            passenger.put("Tags", tags.copy());
            var pair = new BaseEntity(EntityTypes.ARMOR_STAND, LazyReference.computed(NativeNbt.fromMinecraft(tag)));
            var live = clip.createEntity(entity.getLocation(), pair);
            test.assertTrue(copy.apply(live) && clip.getEntities().equals(java.util.List.of(entity)),
                "Confirmed copy did not remove exactly its source");
            var copies = new java.util.ArrayList<Entity>();
            for (var loaded : level.getAllEntities()) if (loaded.entityTags().contains(marker)) copies.add(loaded);
            test.assertTrue(copies.size() == 2 && copies.stream().anyMatch(e -> copies.contains(e.getVehicle())),
                "Expected an attached destination pair");
        } finally {
            var cleanup = new java.util.ArrayList<Entity>();
            for (var loaded : level.getAllEntities()) if (loaded.entityTags().contains(marker)) cleanup.add(loaded);
            cleanup.forEach(Entity::discard);
        }

        for (int behavior = 0; behavior < 4; behavior++) {
            int mode = behavior;
            var root = new ArmorStand(level, pos.getX() + 0.5, pos.getY(), pos.getZ() + 0.5) {
                @Override public Stream<Entity> getSelfAndPassengers() {
                    var stream = super.getSelfAndPassengers();
                    if (mode == 3) {
                        return Stream.concat(stream, Stream.of(this).filter(ignored -> {
                            if (test.getLevel().getEntity(getId()) == this)
                                throw new IllegalStateException("Expected late insertion failure");
                            return false;
                        }));
                    }
                    return stream.filter(member -> {
                        if (member == this || test.getLevel().getEntity(getId()) != this) return true;
                        if (mode == 2) throw new IllegalStateException("Expected late insertion failure");
                        return mode == 0;
                    });
                }
            };
            var rider = new ArmorStand(level, root.getX(), root.getY(), root.getZ()) {
                @Override public void onRemoval(RemovalReason reason) {
                    super.onRemoval(reason);
                    if (mode == 3 && reason == RemovalReason.DISCARDED)
                        throw new IllegalStateException("Expected rider removal failure");
                }
            };
            try {
                test.assertTrue(rider.startRiding(root, true, true), "Mount setup");
                try {
                    boolean accepted = ClipboardEntities.insert(level, root, tag);
                    test.assertTrue(accepted == (mode == 0) && mode < 2, "Incorrect group confirmation");
                } catch (IllegalStateException failure) {
                    if (mode < 2 || !"Expected late insertion failure".equals(failure.getMessage())) throw failure;
                    test.assertTrue(failure.getSuppressed().length == (mode == 3 ? 1 : 0), "Lost cleanup failure");
                }
                test.assertTrue(level.getEntity(root.getId()) == (mode == 0 ? root : null), "Root identity");
                test.assertTrue(level.getEntity(rider.getId()) == (mode == 0 ? rider : null), "Passenger identity");
                test.assertTrue(mode != 0 || rider.getVehicle() == root, "Detached successful passenger");
            } finally {
                if (!rider.isRemoved()) rider.discard();
                if (!root.isRemoved()) root.discard();
            }
        }
        System.out.println("worldedit:entity-insert-ok");
    }
}
