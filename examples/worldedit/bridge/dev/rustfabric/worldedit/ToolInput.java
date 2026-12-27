// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.command.tool.BlockTool;
import com.sk89q.worldedit.command.tool.Tool;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.item.ItemType;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.level.ServerPlayer;

/** Route only JVM-owned bindings through WorldEdit's public interaction events. */
public final class ToolInput {
    private static final Direction[] FACES = Direction.values();

    private ToolInput() {}

    public interface Owner {
        long bindingId();
        Tool resolve(ItemType item, Tool current);
        void publish(ItemType item, Tool tool);
        void rememberWand(String item, int action);
        void enablePickaxe(boolean enabled);
        void publishPickaxe(BlockTool tool);
        BlockTool resolvePickaxe(BlockTool current);
    }

    public static boolean dispatch(Object raw, long owner, String item,
            int x, int y, int z, int face, boolean right) {
        if (!(raw instanceof ServerPlayer player) || owner == 0 || !player.level().getServer().isSameThread()
                || player.hasDisconnected() || !FabricWorldEdit.getPlatform().isHookingEvents()) return false;
        var api = WorldEdit.getInstance();
        var adapter = FabricAdapter.get();
        var actor = adapter.fromNativePlayer(player);
        var current = api.getSessionManager().getIfPresent(actor);
        if (!(current instanceof Owner live) || live.bindingId() != owner
                || player.level().getServer().getPlayerList().getPlayer(player.getUUID()) != player
                || !BuiltInRegistries.ITEM.getKey(player.getMainHandItem().getItem()).toString().equals(item)) {
            return false;
        }
        if (face == -1) return right ? api.handleRightClick(actor) : api.handleArmSwing(actor);
        if (face < 0 || face >= FACES.length) return false;
        var clicked = new Location(actor.getWorld(), x, y, z);
        var direction = adapter.adaptEnumFacing(FACES[face]);
        return right ? api.handleBlockRightClick(actor, clicked, direction) || api.handleRightClick(actor)
            : api.handleBlockLeftClick(actor, clicked, direction) || api.handleArmSwing(actor);
    }
}
