// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.tool.AreaPickaxe;
import com.sk89q.worldedit.command.tool.RecursivePickaxe;
import com.sk89q.worldedit.command.tool.SinglePickaxe;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import java.util.function.Consumer;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;

final class PickaxeLive {
    private PickaxeLive() {}

    static void run(GameTestHelper test, CoreMcPlayer actor, ServerPlayer player, LocalSession session) {
        var source = player.createCommandSourceStack();
        Consumer<String> run = text -> source.getServer().getCommands().performPrefixedCommand(source, text);
        var held = player.getMainHandItem();
        var previous = session.getSuperPickaxe();
        boolean enabled = session.hasSuperPickAxe();
        try {
            player.setItemInHand(InteractionHand.MAIN_HAND, new ItemStack(Items.IRON_PICKAXE));
            run.accept("/sp area 2");
            var area = session.getSuperPickaxe();
            test.assertTrue(area instanceof AreaPickaxe && session.hasSuperPickAxe(), "Area command lost mode");
            session.disableSuperPickAxe();
            test.assertTrue(!session.hasSuperPickAxe() && session.getSuperPickaxe() == area, "Disable reset mode");
            session.enableSuperPickAxe();
            test.assertTrue(session.hasSuperPickAxe() && session.getSuperPickaxe() == area, "Enable reset mode");
            run.accept("/sp area 2");
            test.assertTrue(session.getSuperPickaxe() instanceof AreaPickaxe && session.getSuperPickaxe() != area,
                "Explicit selection preserved old identity");
            run.accept("/sp recursive 1.5");
            var recursive = session.getSuperPickaxe();
            test.assertTrue(recursive instanceof RecursivePickaxe && recursive == session.getSuperPickaxe(),
                "Recursive mode missing or unstable");

            session.disableSuperPickAxe();
            int[] calls = {0};
            var custom = new SinglePickaxe() {
                @Override public boolean actPrimary(Platform server, LocalConfiguration config, Player target,
                        LocalSession current, Location clicked, Direction face) {
                    calls[0]++;
                    test.assertTrue(current == session && current.getSuperPickaxe() == this, "Stale custom callback");
                    run.accept("/sp single");
                    return true;
                }
            };
            session.setSuperPickaxe(custom);
            test.assertTrue(!session.hasSuperPickAxe() && session.getSuperPickaxe() == custom,
                "Setting a disabled pickaxe activated it");
            session.enableSuperPickAxe();
            test.assertTrue(WorldEdit.getInstance().handleBlockLeftClick(actor,
                new Location(actor.getWorld(), 2, 160, -3), Direction.NORTH), "Custom hit was ignored");
            test.assertTrue(calls[0] == 1 && session.getSuperPickaxe().getClass() == SinglePickaxe.class,
                "Nested command did not replace the custom tool");
            session.setSuperPickaxe(previous);
            test.assertTrue(previous == session.getSuperPickaxe(), "Built-in assignment lost caller identity");
            System.out.println("RF_PICKAXE_API area recursive toggle override nested OK");
        } finally {
            player.setItemInHand(InteractionHand.MAIN_HAND, held);
            session.setSuperPickaxe(previous);
            if (enabled) session.enableSuperPickAxe();
            else session.disableSuperPickAxe();
        }
    }
}
