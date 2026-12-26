package net.minecraft.world.item;

// Distinct runtime items can look identical in an equality-based map.
public record Item(int key) {}
