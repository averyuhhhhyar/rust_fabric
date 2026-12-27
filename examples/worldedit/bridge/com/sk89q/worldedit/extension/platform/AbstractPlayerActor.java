// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extension.platform;

import com.sk89q.worldedit.MaxChangedBlocksException;
import com.sk89q.worldedit.NotABlockException;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.TargetBlock;
import com.sk89q.worldedit.util.auth.AuthorizationException;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.gamemode.GameMode;
import com.sk89q.worldedit.world.gamemode.GameModes;
import com.sk89q.worldedit.world.item.ItemTypes;
import dev.rustfabric.worldedit.ActorColumn;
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

    @Override public void findFreePosition(Location position) { ActorColumn.search(this, position, false); }
    @Override public void findFreePosition() { findFreePosition(getBlockLocation()); }
    @Override public void setOnGround(Location position) { ActorColumn.search(this, position, true); }
    @Override public boolean ascendLevel() { return ActorColumn.level(this, false); }
    @Override public boolean descendLevel() { return ActorColumn.level(this, true); }
    @Override public boolean ascendToCeiling(int clearance) { return ascendToCeiling(clearance, true); }
    @Override public boolean ascendUpwards(int distance) { return ascendUpwards(distance, true); }

    @Override public boolean ascendToCeiling(int clearance, boolean alwaysGlass) {
        return ActorColumn.rise(this, true, clearance, alwaysGlass);
    }

    @Override public boolean ascendUpwards(int distance, boolean alwaysGlass) {
        return ActorColumn.rise(this, false, distance, alwaysGlass);
    }

    @Override public void floatAt(int x, int y, int z, boolean alwaysGlass) {
        if (alwaysGlass || !isAllowedToFly()) {
            var below = BlockVector3.at(x, y - 1, z);
            if (!getWorld().getBlock(below).getBlockType().getMaterial().isSolid()) {
                try (var edit = WorldEdit.getInstance().newEditSession(this)) {
                    edit.setBlock(below, BlockTypes.GLASS.getDefaultState());
                } catch (MaxChangedBlocksException ignored) {
                    // WorldEdit attempts the teleport even if it cannot place the platform.
                }
            }
        } else {
            setFlying(true);
        }
        trySetPosition(Vector3.at(x + 0.5, y, z + 0.5));
    }

    private static boolean advance(TargetBlock trace, boolean solid) {
        for (Location cell = trace.getCurrentBlock(); cell != null; cell = trace.getNextBlock()) {
            var block = cell.getExtent().getBlock(cell.toVector().toBlockPoint());
            if (block.getBlockType().getMaterial().isSolid() == solid) return true;
        }
        return false;
    }

    @Override public boolean passThroughForwardWall(int range) {
        var trace = new TargetBlock(this, range, 0.2);
        // Recheck the wall cell before advancing to free space.
        if (!advance(trace, true) || !advance(trace, false)) return false;
        setOnGround(trace.getCurrentBlock());
        return true;
    }

    protected boolean isAllowedToFly() { return false; }
    protected void setFlying(boolean flying) {}
    public <B extends BlockStateHolder<B>> void sendFakeBlock(BlockVector3 position, B block) {}

    public Location getBlockTrace(int range) { return getBlockTrace(range, false); }

    public Location getBlockTrace(int range, boolean last) {
        return getBlockTrace(range, last, null);
    }

    public Location getBlockTraceFace(int range, boolean last) {
        return getBlockTraceFace(range, last, null);
    }

    public Location getBlockTrace(int range, boolean last, Mask mask) {
        var trace = new TargetBlock(this, range, 0.2);
        if (mask != null) trace.setStopMask(mask);
        return last ? trace.getAnyTargetBlock() : trace.getTargetBlock();
    }

    public Location getBlockTraceFace(int range, boolean last, Mask mask) {
        var trace = new TargetBlock(this, range, 0.2);
        if (mask != null) trace.setStopMask(mask);
        return last ? trace.getAnyTargetBlockFace() : trace.getTargetBlockFace();
    }

    public Location getSolidBlockTrace(int range) {
        return new TargetBlock(this, range, 0.2).getSolidTargetBlock();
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
