package net.minecraft.world.entity.player;

import net.minecraft.world.item.ItemStack;

public final class Inventory {
    private final ItemStack[] items;

    public Inventory() {
        this(new ItemStack[] {new ItemStack(true), new ItemStack(false)});
    }

    public Inventory(ItemStack[] items) { this.items = items.clone(); }
    public int getContainerSize() { return items.length; }
    public ItemStack getItem(int slot) { return items[slot]; }
}
