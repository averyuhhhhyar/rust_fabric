// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.CuboidRegion;
import com.sk89q.worldedit.session.ClipboardHolder;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.entity.EntityTypes;
import dev.rustfabric.worldedit.NativeNbt;
import dev.rustfabric.worldedit.SessionClipboards;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.function.Consumer;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.ListTag;
import net.minecraft.nbt.StringTag;
import net.minecraft.world.entity.Entity;

final class ClipboardEntityLive {
    private ClipboardEntityLive() {}

    private static List<Entity> marked(GameTestHelper test, String marker) {
        var result = new ArrayList<Entity>();
        for (var entity : test.getLevel().getAllEntities()) {
            if (entity.entityTags().contains(marker)) result.add(entity);
        }
        return result;
    }

    static void run(GameTestHelper test, LocalSession session, BlockVector3 point,
                    Consumer<String> command, byte[] id) throws Exception {
        var copy = new BlockArrayClipboard(new CuboidRegion(point, point));
        copy.setBlock(point, BlockTypes.AIR.getDefaultState());
        String marker = "rf_clip_" + UUID.randomUUID();
        var tags = new ListTag();
        tags.add(StringTag.valueOf(marker));
        var root = new CompoundTag();
        root.put("Tags", tags);
        var state = new BaseEntity(EntityTypes.ARMOR_STAND, LazyReference.computed(NativeNbt.fromMinecraft(root)));
        var at = new Location(copy, point.x() + 0.5, point.y(), point.z() + 0.5, 45f, 0f);
        copy.createEntity(at, state);
        dev.rustfabric.worldedit.TransferBounds.run(BlockTypes.STONE.getDefaultState(), copy);
        try {
            var holder = new ClipboardHolder(copy);
            session.setClipboard(holder);
            int[] header = new int[14];
            long version = SessionClipboards.describe(id, header, new double[12]);
            test.assertTrue(version > 0 && header[12] > 36, "Missing entity transfer");
            int[] cells = {-1};
            int shortCount = SessionClipboards.download(id, version, cells,
                    new byte[header[10]], new byte[header[11] + header[12] - 1]);
            test.assertTrue(shortCount == -1 && cells[0] == -1, "Partial entity transfer");
            command.accept("//paste -o");
            test.assertTrue(marked(test, marker).isEmpty(), "Implicit entity paste");
            command.accept("//paste -o -e");
            var placed = marked(test, marker);
            test.assertTrue(placed.size() == 1, "Explicit entity paste");
            test.assertTrue(placed.getFirst() instanceof net.minecraft.world.entity.decoration.ArmorStand,
                    "Unexpected pasted entity type " + placed.getFirst().getType());
            command.accept("//copy -e");
            var loaded = session.getClipboard();
            var data = loaded.getClipboard();
            test.assertTrue(loaded != holder && data.getEntities().size() == 1, "Entity capture");
            var entity = data.getEntities().getFirst();
            test.assertTrue(entity.getState().getType() == EntityTypes.ARMOR_STAND
                    && entity.getLocation().toVector().toBlockPoint().equals(point)
                    && entity.getState().getNbt() != null, "Detached entity contents");
            data.setOrigin(point);
            command.accept("//rotate 90");
            test.assertTrue(session.getClipboard() == loaded && !loaded.getTransform().isIdentity()
                    && data.getEntities().size() == 1, "Entity rotation");
            test.assertTrue(entity.remove(), "Local entity removal");
            command.accept("//paste -o -e");
            test.assertTrue(marked(test, marker).size() == 1, "Stale native entities survived removal");
            SessionClipboards.describe(id, header, new double[12]);
            test.assertTrue(header[12] == 0, "Entity records were not cleared");
        } finally {
            marked(test, marker).forEach(Entity::discard);
        }
        System.out.println("RF_CLIPBOARD_ENTITIES explicit paste, copy, alias refresh and removal OK");
    }
}
