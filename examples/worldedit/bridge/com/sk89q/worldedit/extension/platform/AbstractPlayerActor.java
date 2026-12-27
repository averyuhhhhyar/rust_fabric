// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.NotABlockException;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.auth.AuthorizationException;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.gamemode.GameMode;
import com.sk89q.worldedit.world.gamemode.GameModes;
import com.sk89q.worldedit.world.item.ItemTypes;
import dev.rustfabric.worldedit.DirectionValues;
import java.io.File;

public abstract class AbstractPlayerActor implements Actor, Player, Cloneable {
    private static final Direction[] DIRECTIONS = Direction.values();

    public final Extent getExtent() { return getWorld(); }
    public boolean isPlayer() { return true; }
    public boolean remove() { return false; }
    public boolean canDestroyBedrock() { return hasPermission("worldedit.override.bedrock"); }
    public void checkPermission(String permission) throws AuthorizationException {
        if (!hasPermission(permission)) throw new AuthorizationException();
    }

    public GameMode getGameMode() { return GameModes.SURVIVAL; }
    public void setGameMode(GameMode mode) {}

    public boolean isHoldingPickAxe() {
        var type = getItemInHand(HandSide.MAIN_HAND).getType();
        return type == ItemTypes.IRON_PICKAXE || type == ItemTypes.WOODEN_PICKAXE
            || type == ItemTypes.STONE_PICKAXE || type == ItemTypes.DIAMOND_PICKAXE
            || type == ItemTypes.GOLDEN_PICKAXE || type == ItemTypes.NETHERITE_PICKAXE;
    }

    public BaseBlock getBlockInHand(HandSide hand) throws WorldEditException {
        var type = getItemInHand(hand).getType();
        var block = type.getBlockType();
        if (block == null) throw new NotABlockException(type);
        return block.getDefaultState().toBaseBlock();
    }

    public Location getBlockOn() {
        var current = getLocation();
        return current.setPosition(current.setY(current.getY() - 1).toVector().floor());
    }

    public Direction getCardinalDirection() { return getCardinalDirection(0); }
    public Direction getCardinalDirection(int yawOffset) {
        var current = getLocation();
        int index = DirectionValues.facing(current.getYaw(), current.getPitch(), yawOffset);
        return index < 0 ? null : DIRECTIONS[index];
    }

    public boolean trySetPosition(Vector3 position) {
        var current = getLocation();
        return trySetPosition(position, current.getPitch(), current.getYaw());
    }

    public File openFileOpenDialog(String[] extensions) {
        printError(TranslatableComponent.of("worldedit.platform.no-file-dialog"));
        return null;
    }

    public File openFileSaveDialog(String[] extensions) {
        printError(TranslatableComponent.of("worldedit.platform.no-file-dialog"));
        return null;
    }

    @Override public boolean equals(Object other) {
        return other instanceof Player player && player.getName().equals(getName());
    }
    @Override public int hashCode() { return getName().hashCode(); }
    @Override public Object clone() throws CloneNotSupportedException {
        throw new CloneNotSupportedException("Not supported");
    }
    public void dispatchCUIEvent(CUIEvent event) {}
}
