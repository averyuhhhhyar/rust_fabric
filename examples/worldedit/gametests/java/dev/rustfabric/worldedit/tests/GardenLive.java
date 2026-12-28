// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.tool.FloatingTreeRemover;
import com.sk89q.worldedit.command.tool.QueryTool;
import com.sk89q.worldedit.command.tool.TreePlanter;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.item.ItemTypes;
import java.util.function.Consumer;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;

final class GardenLive {
    private GardenLive() {}

    static void run(GameTestHelper test, CoreMcPlayer actor, ServerPlayer player, LocalSession session)
            throws Exception {
        var item = ItemTypes.STICK;
        var source = player.createCommandSourceStack();
        Consumer<String> run = text -> source.getServer().getCommands().performPrefixedCommand(source, text);
        run.accept("/tool tree oak");
        var oak = session.getTool(item);
        test.assertTrue(oak instanceof TreePlanter && oak.canUse(actor) && oak == session.getTool(item),
            "Tree tool was missing or unstable");
        run.accept("/tool tree worldedit:pine");
        var tool = session.getTool(item);
        test.assertTrue(tool instanceof TreePlanter && tool != oak && tool == session.getTool(item),
            "Tree command did not replace oak with pine");
        run.accept("/tool deltree");
        var remover = session.getTool(item);
        test.assertTrue(remover instanceof FloatingTreeRemover && remover == session.getTool(item),
            "Missing or unstable tree remover");
        run.accept("/tool info");
        var query = session.getTool(item);
        test.assertTrue(query instanceof QueryTool && query == session.getTool(item), "Missing or unstable query");
        CycleLive.run(test, actor, player, session, run);
        run.accept("/tool unbind");
        test.assertTrue(session.getTool(item) == null, "Tree command binding remained after removal");
        session.setTool(item, oak);
        test.assertTrue(session.getTool(item) == oak, "Plugin tree binding lost identity");

        // Exercise the observed pine through the plugin API with an independent edit policy.
        var api = WorldEdit.getInstance();
        var platform = api.getPlatformManager().queryCapability(Capability.GAME_HOOKS);
        var pos = test.absolutePos(new BlockPos(1, 3, 1));
        var clicked = new Location(actor.getWorld(), pos.getX(), pos.getY() - 1, pos.getZ());
        var level = player.level();
        test.assertTrue(level.getBlockState(pos).isAir(), "Pine test needs clear space");
        var local = new LocalSession();
        int[] visited = {0};
        local.setMask(point -> {
            visited[0]++;
            return false;
        });
        var pine = (TreePlanter) tool;
        test.assertTrue(pine.actPrimary(platform, api.getConfiguration(), actor, local, clicked, Direction.UP)
            && visited[0] > 0 && level.getBlockState(pos).isAir(), "Pine skipped the edit mask");
        local.setMask(null);
        local.setBlockChangeLimit(0);
        test.assertTrue(pine.actPrimary(platform, api.getConfiguration(), actor, local, clicked, Direction.UP)
            && level.getBlockState(pos).isAir(), "Pine exceeded a zero limit");
        System.out.println("RF_GARDEN_API tool replacement removal mask limit OK");
    }
}
