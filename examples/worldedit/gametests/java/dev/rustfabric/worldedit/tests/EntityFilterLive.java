// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.tests;

import java.util.ArrayList;
import java.util.function.Consumer;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.chat.Component;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntityTypes;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;

/** Real commands in one empty column of this disposable GameTest, with an adjacent control. */
final class EntityFilterLive {
    private EntityFilterLive() {}

    static void run(GameTestHelper test, ServerPlayer player) {
        var level = test.getLevel();
        var relative = new BlockPos(1, 2, 1);
        var center = test.absolutePos(relative);
        var position = Vec3.atCenterOf(center);
        var column = new AABB(center.getX(), level.getMinY(), center.getZ(),
            center.getX() + 1, level.getMaxY() + 1, center.getZ() + 1);
        test.assertTrue(level.getEntities(player, column, e -> true).isEmpty(), "Expected empty entity column");
        var source = player.createCommandSourceStack().withPosition(position);
        Consumer<String> run = text -> level.getServer().getCommands().performPrefixedCommand(source, text);
        var fixtures = new ArrayList<Entity>();
        try {
            var item = new ItemEntity(level, position.x(), position.y(), position.z(), new ItemStack(Items.STICK));
            fixtures.add(item);
            test.assertTrue(level.addFreshEntity(item), "Could not add item");
            var other = new ItemEntity(level, position.x() + 1, position.y(), position.z(), new ItemStack(Items.APPLE));
            fixtures.add(other);
            test.assertTrue(level.addFreshEntity(other), "Could not add control item");
            var orb = test.spawn(EntityTypes.EXPERIENCE_ORB, relative);
            fixtures.add(orb);
            var animal = test.spawn(EntityTypes.PIG, relative);
            fixtures.add(animal);
            animal.setCustomName(Component.literal("RF tagged pig"));

            run.accept("/remove drops 0");
            test.assertTrue(item.isRemoved() && !orb.isRemoved() && !animal.isRemoved(), "Wrong drop selection");
            run.accept("/remove all 0");
            test.assertTrue(orb.isRemoved() && !animal.isRemoved(), "Remove-all included a mob or missed XP");
            run.accept("/butcher -a 0");
            test.assertTrue(!animal.isRemoved(), "Tagged protection ignored");
            run.accept("/butcher -t 0");
            test.assertTrue(!animal.isRemoved(), "Animal protection ignored");
            run.accept("/butcher -at 0");
            test.assertTrue(animal.isRemoved(), "Combined category selection missed tagged pig");
            test.assertTrue(!other.isRemoved() && !player.isRemoved(), "Removal crossed request boundary");
            System.out.println("RF_REMOVAL item, XP, tagged animal and radius controls OK");
        } finally {
            for (var entity : fixtures) if (!entity.isRemoved()) entity.discard();
        }
    }
}
