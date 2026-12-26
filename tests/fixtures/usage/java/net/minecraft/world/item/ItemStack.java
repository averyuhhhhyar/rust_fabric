package net.minecraft.world.item;

import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;

public final class ItemStack {
    public static final int[] calls = new int[7];
    private final boolean empty;

    public ItemStack(boolean empty) { this.empty = empty; }
    public boolean isEmpty() { calls[0]++; return empty; }
    public Item getItem() { calls[1]++; return BuiltInRegistries.TEST_ITEM; }
    public int getCount() { calls[2]++; return 3; }
    public int getDamageValue() { calls[3]++; return 2; }
    public int getMaxDamage() { calls[4]++; return 10; }
    public boolean isStackable() { calls[5]++; return false; }
    public Component getHoverName() { calls[6]++; return () -> "Pick ⛏ 🟨"; }
}
