// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.world.registry;

import java.io.DataInputStream;
import java.io.IOException;

/** The Rust decoder writes one set of flags and four scalar values per block entry. */
class SimpleBlockMaterial implements BlockMaterial {
    private int flags;
    private int lightValue;
    private float hardness;
    private float resistance;
    private float slipperiness;

    SimpleBlockMaterial() {}

    SimpleBlockMaterial(DataInputStream input) throws IOException {
        flags = input.readInt();
        lightValue = input.readInt();
        hardness = input.readFloat();
        resistance = input.readFloat();
        slipperiness = input.readFloat();
    }

    private boolean flag(int index) { return (flags & (1 << index)) != 0; }
    private void set(int index, boolean value) {
        int mask = 1 << index;
        flags = value ? flags | mask : flags & ~mask;
    }

    @Override public boolean isAir() { return flag(0); }
    public void setIsAir(boolean value) { set(0, value); }
    @Override public boolean isFullCube() { return flag(1); }
    public void setFullCube(boolean value) { set(1, value); }
    @Override public boolean isOpaque() { return flag(2); }
    public void setOpaque(boolean value) { set(2, value); }
    @Override public boolean isPowerSource() { return flag(3); }
    public void setPowerSource(boolean value) { set(3, value); }
    @Override public boolean isLiquid() { return flag(4); }
    public void setLiquid(boolean value) { set(4, value); }
    @Override public boolean isSolid() { return flag(5); }
    public void setSolid(boolean value) { set(5, value); }
    @Override public boolean isFragileWhenPushed() { return flag(6); }
    public void setFragileWhenPushed(boolean value) { set(6, value); }
    @Override public boolean isUnpushable() { return flag(7); }
    public void setUnpushable(boolean value) { set(7, value); }
    @Override public boolean isTicksRandomly() { return flag(8); }
    public void setTicksRandomly(boolean value) { set(8, value); }
    @Deprecated @Override public boolean isMovementBlocker() { return flag(9); }
    public void setMovementBlocker(boolean value) { set(9, value); }
    @Override public boolean isBurnable() { return flag(10); }
    public void setBurnable(boolean value) { set(10, value); }
    @Override public boolean isToolRequired() { return flag(11); }
    public void setToolRequired(boolean value) { set(11, value); }
    @Override public boolean isReplacedDuringPlacement() { return flag(12); }
    public void setReplacedDuringPlacement(boolean value) { set(12, value); }
    @Override public boolean isTranslucent() { return flag(13); }
    public void setTranslucent(boolean value) { set(13, value); }
    @Override public boolean hasContainer() { return flag(14); }
    public void setHasContainer(boolean value) { set(14, value); }
    @Override public int getLightValue() { return lightValue; }
    public void setLightValue(int value) { lightValue = value; }
    @Override public float getHardness() { return hardness; }
    public void setHardness(float value) { hardness = value; }
    @Override public float getResistance() { return resistance; }
    public void setResistance(float value) { resistance = value; }
    @Override public float getSlipperiness() { return slipperiness; }
    public void setSlipperiness(float value) { slipperiness = value; }
}
