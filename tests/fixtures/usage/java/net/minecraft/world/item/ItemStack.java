package net.minecraft.world.item;

import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;

public final class ItemStack {
    public static final int[] calls = new int[7];
    private final boolean empty;
    private final Component name;
    private final int count;
    private final boolean track;

    public ItemStack(boolean empty) {
        this.empty = empty;
        this.name = () -> "Pick ⛏ 🟨";
        this.count = 3;
        this.track = true;
    }

    // Shared read-only inputs for concurrent snapshot and wire-format tests.
    public ItemStack(boolean empty, int count, Component name) {
        this.empty = empty;
        this.name = name;
        this.count = count;
        this.track = false;
    }

    private void read(int field) {
        if (track) calls[field]++;
    }

    public boolean isEmpty() { read(0); return empty; }
    public Item getItem() { read(1); return BuiltInRegistries.TEST_ITEM; }
    public int getCount() { read(2); return count; }
    public int getDamageValue() { read(3); return 2; }
    public int getMaxDamage() { read(4); return 10; }
    public boolean isStackable() { read(5); return false; }
    public Component getHoverName() { read(6); return name; }
}
