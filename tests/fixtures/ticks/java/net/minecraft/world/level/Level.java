package net.minecraft.world.level;

import net.minecraft.resources.ResourceKey;

public class Level {
    public static final ResourceKey<Level> OVERWORLD = new ResourceKey<>();
    public static final ResourceKey<Level> NETHER = new ResourceKey<>();
    public ResourceKey<Level> key = OVERWORLD;
    public ResourceKey<Level> dimension() { return key; }
}
