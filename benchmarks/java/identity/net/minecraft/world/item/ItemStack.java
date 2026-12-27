package net.minecraft.world.item;

import net.minecraft.core.registries.BuiltInRegistries;

public record ItemStack(Item item) {
    public ItemStack(boolean empty) { this(empty ? null : BuiltInRegistries.item(0)); }
    public boolean isEmpty() { return item == null; }
    public Item getItem() { return item; }
}
