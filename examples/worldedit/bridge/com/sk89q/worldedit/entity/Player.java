// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.entity;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.internal.util.NonAbstractForCompatibility;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.gamemode.GameMode;

public interface Player extends Entity, Actor {
    World getWorld();
    boolean isHoldingPickAxe();
    Direction getCardinalDirection(int yawOffset);
    Direction getCardinalDirection();
    BaseItemStack getItemInHand(HandSide hand);
    BaseBlock getBlockInHand(HandSide hand) throws WorldEditException;
    void giveItem(BaseItemStack item);
    BlockBag getInventoryBlockBag();
    GameMode getGameMode();
    void setGameMode(GameMode mode);
    <B extends BlockStateHolder<B>> void sendFakeBlock(BlockVector3 position, B block);

    void findFreePosition(Location searchPos);
    void findFreePosition();
    void setOnGround(Location searchPos);
    boolean ascendLevel();
    boolean descendLevel();
    boolean ascendToCeiling(int clearance);
    boolean ascendToCeiling(int clearance, boolean alwaysGlass);
    boolean ascendUpwards(int distance);
    boolean ascendUpwards(int distance, boolean alwaysGlass);
    void floatAt(int x, int y, int z, boolean alwaysGlass);
    boolean passThroughForwardWall(int range);

    @Deprecated default Location getBlockIn() { return getBlockLocation(); }
    Location getBlockOn();
    Location getBlockTrace(int range, boolean useLastBlock);
    Location getBlockTrace(int range, boolean useLastBlock, Mask stopMask);
    Location getBlockTraceFace(int range, boolean useLastBlock);
    Location getBlockTraceFace(int range, boolean useLastBlock, Mask stopMask);
    Location getBlockTrace(int range);
    Location getSolidBlockTrace(int range);

    @Deprecated
    default void setPosition(Vector3 position, float pitch, float yaw) {
        trySetPosition(position, pitch, yaw);
    }

    @NonAbstractForCompatibility(delegateName = "setPosition",
        delegateParams = {Vector3.class, float.class, float.class})
    default boolean trySetPosition(Vector3 position, float pitch, float yaw) {
        DeprecationUtil.checkDelegatingOverride(getClass());
        setPosition(position, pitch, yaw);
        return true;
    }
}
