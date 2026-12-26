package net.minecraft.world.item;

import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;

public final class ItemStack {
    private final boolean empty;
    public int count, names, counts, items;

    public ItemStack(boolean empty) { this.empty = empty; }
    public boolean isEmpty() { return empty; }
    public Item getItem() { ++items; return BuiltInRegistries.TEST_ITEM; }
    public int getCount() { ++counts; return count; }
    public int getDamageValue() { return 0; }
    public int getMaxDamage() { return 0; }
    public boolean isStackable() { return true; }
    public Component getHoverName() { ++names; return () -> "Pick ⛏ 🟨"; }
}
