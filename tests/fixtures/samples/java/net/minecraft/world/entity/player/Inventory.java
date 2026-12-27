package net.minecraft.world.entity.player;

import net.minecraft.world.item.ItemStack;

public final class Inventory {
    private final ItemStack empty = new ItemStack(true);
    public final ItemStack stack = new ItemStack(false);

    public int selected;
    public Runnable onSlot;

    public int getSelectedSlot() {
        int before = selected;
        var callback = onSlot;
        onSlot = null;
        if (callback != null) callback.run();
        return before;
    }

    public int getContainerSize() { return 2; }
    public ItemStack getItem(int slot) { return slot == 0 ? empty : stack; }
}
