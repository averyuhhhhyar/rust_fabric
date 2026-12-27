// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.tool.DoubleActionBlockTool;
import com.sk89q.worldedit.command.tool.InvalidToolBindException;
import com.sk89q.worldedit.command.tool.TraceTool;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.item.ItemTypes;
import net.fabricmc.fabric.api.event.player.AttackBlockCallback;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.fabricmc.fabric.api.event.player.UseItemCallback;
import net.minecraft.core.BlockPos;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.phys.BlockHitResult;

import static net.minecraft.core.Direction.NORTH;
import static net.minecraft.core.Direction.UP;
import static net.minecraft.world.InteractionHand.MAIN_HAND;
import static net.minecraft.world.InteractionHand.OFF_HAND;
import static net.minecraft.world.InteractionResult.PASS;
import static net.minecraft.world.InteractionResult.SUCCESS;

/** Dispatch the real Fabric callback chain, including the held-item admission rule. */
final class ToolInputLive implements DoubleActionBlockTool, TraceTool {
    private final StringBuilder calls = new StringBuilder();

    @Override public boolean canUse(Actor actor) { return actor.isPlayer(); }

    @Override public boolean actSecondary(Platform platform, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        if (face != Direction.NORTH || clicked.getBlockX() != -3 || clicked.getBlockY() != 162
                || clicked.getBlockZ() != 7 || Request.request().getSession() != session) {
            throw new AssertionError("Attack lost its face, position or request");
        }
        // Re-enter the live binding API during this callback.
        try {
            session.setTool(ItemTypes.STICK, this);
        } catch (InvalidToolBindException failure) {
            throw new AssertionError(failure);
        }
        calls.append("hit ");
        return true;
    }

    @Override public boolean actPrimary(Platform platform, LocalConfiguration config, Player player,
            LocalSession session, Location clicked, Direction face) {
        calls.append(face == Direction.UP ? "use " : "pick ");
        return face == Direction.NORTH;
    }

    @Override public boolean actPrimary(Platform platform, LocalConfiguration config, Player player,
            LocalSession session) {
        calls.append("trace ");
        return true;
    }

    static void run(GameTestHelper test, Player actor, ServerPlayer player) throws Exception {
        var sessions = WorldEdit.getInstance().getSessionManager();
        var session = sessions.get(actor);
        var original = player.getMainHandItem();
        var previous = session.getSuperPickaxe();
        var level = player.level();
        var at = new BlockPos(-3, 162, 7);
        var attack = AttackBlockCallback.EVENT.invoker();
        var tool = new ToolInputLive();
        try {
            player.setItemInHand(MAIN_HAND, new ItemStack(Items.STICK));
            session.setTool(ItemTypes.STICK, tool);
            test.assertTrue(attack.interact(player, level, OFF_HAND, at, NORTH) == PASS, "Off-hand admission");
            test.assertTrue(attack.interact(player, level, MAIN_HAND, at, NORTH) == SUCCESS, "Bound attack");
            var hit = new BlockHitResult(player.position(), UP, at, false);
            test.assertTrue(UseBlockCallback.EVENT.invoker().interact(player, level, MAIN_HAND, hit) == SUCCESS,
                "Use did not fall through to the trace tool");
            test.assertTrue(UseItemCallback.EVENT.invoker().interact(player, level, MAIN_HAND) == SUCCESS,
                "Duplicate use lost the cancellation");
            test.assertTrue(tool.calls.toString().equals("hit use trace "), "Wrong dispatch order " + tool.calls);
            var source = player.createCommandSourceStack();
            source.getServer().getCommands().performPrefixedCommand(source, "/tool unbind");
            test.assertTrue(session.getTool(ItemTypes.STICK) == null
                && attack.interact(player, level, MAIN_HAND, at, NORTH) == PASS, "Command unbind ignored");
            player.setItemInHand(MAIN_HAND, new ItemStack(Items.IRON_PICKAXE));
            session.setSuperPickaxe(tool);
            session.enableSuperPickAxe();
            test.assertTrue(attack.interact(player, level, MAIN_HAND, at, NORTH) == SUCCESS
                && tool.calls.toString().equals("hit use trace pick "), "Custom super pickaxe " + tool.calls);
            session.disableSuperPickAxe();
            session.setSuperPickaxe(previous);
            player.setItemInHand(MAIN_HAND, new ItemStack(Items.STICK));
            session.setTool(ItemTypes.STICK, tool);
            sessions.remove(actor);
            var replacement = sessions.get(actor);
            test.assertTrue(replacement.getTool(ItemTypes.STICK) == null
                && attack.interact(player, level, MAIN_HAND, at, NORTH) == PASS
                && tool.calls.toString().equals("hit use trace pick "), "Detached session received input");
        } finally {
            player.setItemInHand(MAIN_HAND, original);
            sessions.remove(actor);
        }
        System.out.println("RF_TOOL custom Fabric input, nested bind, command unbind, pickaxe and retirement OK");
    }
}
