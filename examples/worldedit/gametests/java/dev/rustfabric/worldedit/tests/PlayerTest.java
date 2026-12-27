// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.mojang.authlib.GameProfile;
import com.sk89q.worldedit.NotABlockException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.coremc.internal.CoreMcPlayer;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import io.netty.channel.embedded.EmbeddedChannel;
import java.util.Optional;
import java.util.UUID;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.component.DataComponents;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.Connection;
import net.minecraft.network.chat.Component;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.server.permissions.LevelBasedPermissionSet;
import net.minecraft.world.Container;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Blocks;

/** Run against the actual mod and a logged-in server player. No external client is needed. */
public final class PlayerTest {
    @GameTest
    public void liveActor(GameTestHelper test) throws Exception {
        var level = test.getLevel();
        var server = level.getServer();
        var players = server.getPlayerList();
        var profile = new GameProfile(UUID.randomUUID(), "RFActor");
        var cookie = CommonListenerCookie.createInitial(profile, false);
        var player = new ServerPlayer(server, level, profile, cookie.clientInformation());
        var wire = new Connection(PacketFlow.SERVERBOUND);
        var channel = new EmbeddedChannel(wire);
        try {
            players.op(player.nameAndId(), Optional.of(LevelBasedPermissionSet.OWNER), Optional.empty());
            players.placeNewPlayer(wire, player, cookie);
            var adapter = FabricAdapter.get();
            var source = server.createCommandSourceStack(level);
            var console = adapter.adaptCommandSource(source);
            test.assertTrue(!console.isPlayer() && console.getSessionKey().isActive(), "Console key");
            var actor = (CoreMcPlayer) adapter.adaptCommandSource(source.withEntity(player));
            var sessions = WorldEdit.getInstance().getSessionManager();
            try {
                var key = actor.getSessionKey();
                test.assertTrue(actor.getPlayer() == player && key.getUniqueId().equals(player.getUUID()), "Player ID");
                test.assertTrue(key.isPersistent() && key.isActive() && key.getName().equals("RFActor"), "Session key");
                var second = adapter.fromNativePlayer(player);
                test.assertTrue(sessions.get(actor) == sessions.get(second), "Duplicate wrapper session");
                test.assertTrue(actor.canDestroyBedrock(), "Operator command permission");
                actor.checkPermission("worldedit.override.bedrock");
                actor.printInfo(TextComponent.of("Actor: ☃"));
                player.setYRot(22.5f);
                player.setXRot(67.5f);
                test.assertTrue(actor.getCardinalDirection() == Direction.SOUTHWEST, "Yaw boundary");
                player.setXRot(Math.nextUp(67.5f));
                test.assertTrue(actor.getCardinalDirection(180) == Direction.DOWN, "Pitch before offset");
                hands(test, actor, player);
                world(test, actor);
            } finally {
                sessions.remove(actor);
            }
        } finally {
            try {
                if (players.getPlayer(player.getUUID()) == player) players.remove(player);
                players.deop(player.nameAndId());
            } finally {
                channel.finishAndReleaseAll();
            }
        }
        System.out.println("RF_ACTOR live player, permissions, registry, session and tile data OK");
        test.succeed();
    }

    private static void hands(GameTestHelper test, CoreMcPlayer actor, ServerPlayer player) throws Exception {
        player.setItemInHand(InteractionHand.MAIN_HAND, new ItemStack(Items.OAK_LOG, 3));
        var tool = new ItemStack(Items.STICK, 7);
        tool.set(DataComponents.CUSTOM_NAME, Component.literal("branch"));
        player.setItemInHand(InteractionHand.OFF_HAND, tool);
        var item = actor.getItemInHand(HandSide.OFF_HAND);
        test.assertTrue(item.getAmount() == 7 && item.getType().id().equals("minecraft:stick"), "Off-hand stack");
        test.assertTrue(actor.getBlockInHand(HandSide.MAIN_HAND).getBlockType().id().equals("minecraft:oak_log"),
            "Main-hand block");
        try {
            actor.getBlockInHand(HandSide.OFF_HAND);
            throw new AssertionError("Stick accepted as a block");
        } catch (NotABlockException expected) {
            test.assertTrue(expected.getRichMessage() != null, "Missing held-item error");
        }
        tool.set(DataComponents.CUSTOM_NAME, Component.literal("new"));
        tool.setCount(2);
        var copy = FabricAdapter.get().toNativeItemStack(item);
        test.assertTrue(copy.getCount() == 7 && copy.get(DataComponents.CUSTOM_NAME).getString().equals("branch"),
            "Deferred component conversion observed a later mutation");
    }

    private static void world(GameTestHelper test, CoreMcPlayer actor) throws Exception {
        var adapter = FabricAdapter.get();
        var level = test.getLevel();
        var world = actor.getWorld();
        test.assertTrue(adapter.toNativeWorld(world) == level && world.isValid(), "World identity");
        var platform = WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.GAME_HOOKS);
        test.assertTrue(platform.matchWorld(world) == world, "Platform world ownership");
        var pos = test.absolutePos(new BlockPos(2, 2, 2));
        BlockVector3 point = adapter.adapt(pos);
        test.assertTrue(adapter.toNativeBiome(world.getBiome(point)) == level.getBiome(pos).value(), "Biome");
        var chest = Blocks.CHEST.defaultBlockState();
        level.setBlockAndUpdate(pos, chest);
        var container = (Container) level.getBlockEntity(pos);
        container.setItem(0, new ItemStack(Items.DIAMOND, 7));
        var before = world.getFullBlock(point);
        container.setItem(0, new ItemStack(Items.STICK));
        test.assertTrue(adapter.toNativeBlockState(before.toImmutableState()) == chest, "Block state ID");
        test.assertTrue(world.setBlock(point, before, SideEffectSet.none()), "Same-state tile replacement");
        var slot = ((Container) level.getBlockEntity(pos)).getItem(0);
        test.assertTrue(slot.is(Items.DIAMOND) && slot.getCount() == 7, "Block entity snapshot");
        test.assertTrue(world.setBlock(point, adapter.fromNativeBlockState(Blocks.STONE.defaultBlockState())),
            "Block replacement");
        test.assertTrue(level.getBlockState(pos).is(Blocks.STONE), "Write did not reach the world");
    }
}
