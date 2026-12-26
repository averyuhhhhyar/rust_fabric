package net.minecraft.world.entity.player;

import net.minecraft.world.item.ItemStack;

public final class Inventory {
    public int getContainerSize() { return 2; }
    public ItemStack getItem(int slot) { return new ItemStack(slot == 0); }
}
